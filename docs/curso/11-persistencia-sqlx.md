# 11 · Persistencia con SQLx

<!-- course: phase="C · Datos y consistencia" hours="8-10" summary="PostgreSQL con SQLx: migraciones, pool, consultas comprobadas al compilar, transacciones, filas convertidas al dominio con TryFrom, un repositorio asíncrono genérico y tests contra una base real." -->

**Rama:** `feature/m11-sqlx` · **OpenSpec:** [`m11-sqlx`](../../openspec/changes/archive/2026-12-10-m11-sqlx/proposal.md) · **Plan original:** [módulo 11](../plan/11-persistencia-sqlx.md)

## Qué vas a aprender

- Levantar PostgreSQL para desarrollo y versionar el esquema con migraciones.
- Escribir SQL que **el compilador comprueba** contra la base con `query!` y `query_as!`.
- Abrir transacciones explícitas y entender por qué un `?` antes del `commit` deshace todo.
- Convertir filas en tipos del dominio con `TryFrom`, sin confiar a ciegas en lo que devuelve la base.
- Declarar un *trait* con métodos asíncronos que se puedan usar desde Axum, y por qué no admite `dyn`.
- Probar el repositorio contra una base real con `#[sqlx::test]`.
- Compilar sin base de datos en CI con los metadatos de `cargo sqlx prepare`.

## Puente desde Java

| Java | Rust |
|------|------|
| JPA / Hibernate | SQLx: SQL explícito, sin ORM ni carga perezosa |
| Entidades `@Entity` | Structs de fila y conversión explícita al dominio con `TryFrom` |
| HikariCP | `PgPool`, el *pool* integrado en SQLx |
| Flyway / Liquibase | Ficheros `migrations/NNNN_nombre.sql` y `sqlx::migrate!` |
| `@Transactional` | `let mut tx = pool.begin().await?; ...; tx.commit().await?` |
| *Rollback* al lanzar una excepción | *Rollback* al soltar `tx` sin `commit` |
| Errores de SQL en ejecución | `query!` los detecta **al compilar** |
| Testcontainers | `#[sqlx::test]`: una base temporal por test |
| Interfaz de repositorio + `@Profile` | *Trait* genérico + una implementación por almacenamiento |

SQLx no es un ORM. Escribes SQL y SQLx lo comprueba contra el esquema real en tiempo de compilación. Si te gusta el estilo ORM, existen SeaORM (asíncrono) y Diesel (con un DSL de consultas). Aquí se usa SQLx para que el SQL se vea.

## Qué es SQLx y cómo trabaja

**SQLx** es una biblioteca asíncrona para hablar con bases de datos SQL. No genera consultas ni gestiona entidades: tú escribes el SQL y ella se ocupa de las conexiones, de enviar los parámetros y de convertir las filas en tipos de Rust. Lo que la distingue es que **comprueba tus consultas contra la base de datos al compilar**.

| Pieza | Qué es | En Java |
|-------|--------|---------|
| `PgPool` | Un conjunto de conexiones abiertas que se reparten entre las tareas | HikariCP + `DataSource` |
| `query!`, `query_as!` | Macros que validan el SQL al compilar y devuelven filas con tipos | No hay equivalente; jOOQ se acerca generando código |
| `query`, `query_as` (sin `!`) | Las mismas consultas sin comprobación al compilar | `JdbcTemplate` |
| `Transaction` | Una conexión con una transacción abierta | `@Transactional`, `TransactionTemplate` |
| `migrate!` | Aplica los ficheros SQL pendientes de `migrations/` | Flyway |
| `sqlx-cli` | Herramienta de línea de comandos: crear la base, migrar, preparar metadatos | El plugin de Flyway |

SQLx trabaja en dos momentos distintos, y casi todas las dudas del capítulo se resuelven sabiendo en cuál estás:

```mermaid
flowchart TB
    subgraph compile ["Al compilar (cargo build)"]
        direction LR
        macro["query_as!(ShowRow, SQL, id)<br/>en tu código"] --> has_db{"¿Hay<br/>DATABASE_URL?"}
        has_db -->|"sí"| ask["pregunta a PostgreSQL:<br/>¿es válida? ¿qué tipos<br/>entran y salen?"]
        has_db -->|"no"| cache["lee la respuesta guardada<br/>en .sqlx/"]
        ask --> code["genera código Rust<br/>con los tipos exactos"]
        cache --> code
    end
    subgraph run ["En ejecución"]
        direction LR
        handler["handler"] -->|"pide una conexión"| pool["PgPool<br/>10 conexiones"]
        pool -->|"consulta ya preparada"| pg[("PostgreSQL")]
        pg -->|"filas"| row["ShowRow"] -->|"TryFrom"| domain["Show"]
    end
    compile ~~~ run
```

Para seguir el capítulo necesitas una base de datos en marcha. Se usa **Docker Compose**: un fichero `docker-compose.yml` describe los contenedores (aquí, un PostgreSQL) y `docker compose up -d` los arranca. Si no has usado Docker, piensa en un contenedor como un programa empaquetado con todo lo que necesita, que se arranca y se borra sin instalar nada en tu máquina.

### Las tablas

El esquema crece a lo largo del curso. Así queda al final; cada servicio escribe solo en sus tablas:

```mermaid
erDiagram
    shows ||--o{ sessions : "tiene"
    inventory ||--o{ bookings : "se reserva en"
    bookings ||--o| charges : "se cobra en"
    bookings ||--o{ tickets : "emite"
    shows {
        uuid id PK
        text title
        text kind
        text city
    }
    sessions {
        uuid id PK
        uuid show_id FK
        jsonb layout
        int capacity
    }
    inventory {
        uuid session_id PK
        int capacity
        int sold
    }
    bookings {
        uuid id PK
        uuid session_id FK
        text status
        text idempotency_key UK
    }
    charges {
        uuid booking_id PK
        text status
    }
    tickets {
        uuid id PK
        uuid booking_id
        int position
    }
```

| Tablas | Servicio dueño | Capítulo |
|--------|----------------|----------|
| `shows`, `sessions` | `catalog` | 11 |
| `inventory`, `bookings` | `booking` | 12 |
| `outbox`, `processed_events` | Infraestructura de eventos, compartida | 14 |
| `charges` | `payments` | 15 |
| `tickets` | `tickets` | 15 |
| `notifications` | `notifications` | 15 |

## PostgreSQL en local

[`docker-compose.yml`](../../docker-compose.yml#L20-L34 "postgres:") levanta un PostgreSQL 17 con usuario, contraseña y base `taquilla`. [`.env.example`](../../.env.example) tiene la URL de conexión:

```bash
docker compose up -d postgres
export DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla
```

> [!WARNING]
> Si copias `.env.example` a `.env`, las macros de SQLx leerán `DATABASE_URL` de ese fichero **al compilar** y necesitarán la base levantada. Sin `.env` y sin la variable, compilan con los metadatos guardados en `.sqlx/` (más abajo).

## Migraciones

El esquema vive en ficheros SQL numerados, como en Flyway. [`0001_catalog.sql`](../../migrations/0001_catalog.sql#L3-L36 "create table shows .. create index sessions_show_idx") crea `shows` y `sessions`:

```sql
create table sessions (
    id         uuid primary key,
    show_id    uuid not null references shows (id) on delete cascade,
    starts_at  timestamptz not null,
    layout     jsonb not null,
    capacity   integer not null check (capacity >= 0),
    sold       integer not null default 0,
    version    bigint not null default 0,
    constraint sold_within_capacity check (sold >= 0 and sold <= capacity)
);
```

Tres decisiones de diseño:

- **`layout jsonb`.** El `Capacity` del dominio (general, zonas o butacas, capítulo 03) es un `enum` con datos distintos en cada variante. Partirlo en tablas sería mucho SQL para algo que siempre se lee entero, así que se guarda como JSON con el mismo formato de serde del capítulo 06. `capacity` guarda además el total, para poder comprobar el aforo en SQL.
- **`sold_within_capacity`.** Es la **red de seguridad**: aunque un fallo del código intente vender de más, la base lo rechaza. En el capítulo 12 la venta concurrente se apoya en ella.
- **`title_key` y `city_key`.** Copias en minúsculas para buscar sin distinguir mayúsculas. Las calcula Rust con `to_lowercase`, igual que el catálogo en memoria, para no depender de la *collation* de la base (en contenedores suele ser `C`, que solo pasa a minúsculas el ASCII: `CLÁSICO` quedaría `clÁsico`).

> **Así evolucionó.** En la versión 1.2.0 las plazas vendidas dejaron el catálogo. `sold` era una columna de `sessions`, pero quien la escribía era `booking`, y dos servicios no deberían compartir un dato que cambia en cada venta. La migración [`0006_booking_inventory.sql`](../../migrations/0006_booking_inventory.sql#L8-L20 "create table inventory") crea la tabla `inventory` de booking, copia en ella las ventas y quita `sold` de `sessions`. El *constraint* sigue existiendo con otro nombre, `inventory_sold_within_capacity`. La [página de arquitectura](arquitectura.md) explica cómo llegan las sesiones a booking. No se editó la `0001`: las migraciones publicadas no se tocan.

[`0002_booking.sql`](../../migrations/0002_booking.sql#L3-L27 "create table bookings .. create index outbox_unpublished_idx") prepara `bookings` (capítulo 12) y la tabla `outbox` (capítulo 14).

El servicio aplica las migraciones pendientes al arrancar. [`MIGRATOR`](../../services/catalog/src/repository/postgres.rs#L22-L25 "pub static MIGRATOR") las **incrusta en el binario** al compilar:

```rust
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");
```

La ruta es relativa al `Cargo.toml` del crate. Las migraciones aplicadas quedan anotadas en la tabla `_sqlx_migrations`, con su *checksum*: si alguien edita una ya aplicada, el arranque falla. Una migración publicada no se toca; se añade otra.

## Un repositorio asíncrono

En el capítulo 10, los *handlers* leían un `Arc<RwLock<Catalog>>`. Ahora el catálogo puede estar en memoria o en PostgreSQL, y los *handlers* no deben saber dónde. Para eso existe [`CatalogRepository`](../../services/catalog/src/repository.rs#L92-L115 "pub trait CatalogRepository"):

```rust
pub trait CatalogRepository: Clone + Send + Sync + 'static {
    fn search(&self, filter: &Filter, page: usize, size: usize)
        -> impl Future<Output = Result<Found, RepoError>> + Send;
    fn find(&self, id: ShowId) -> impl Future<Output = Result<Option<Show>, RepoError>> + Send;
    fn publish(&self, show: Show) -> impl Future<Output = Result<(), RepoError>> + Send;
}
```

¿Por qué no `async fn search(...)`? Se puede escribir, pero entonces el *trait* no dice nada de si el futuro es `Send`, y Axum exige que lo sea: los *handlers* se ejecutan en un *runtime* multihilo y pueden cambiar de hilo en cada `.await` (capítulo 09). Escribir el tipo de retorno a mano permite añadir `+ Send`. Las implementaciones sí pueden usar `async fn`, y el compilador comprueba que cumplen la promesa.

> [!IMPORTANT]
> **Un *trait* con métodos asíncronos no admite `dyn`.** Cada implementación devuelve un tipo de futuro propio, de tamaño distinto, y un `dyn CatalogRepository` no sabría cuánto ocupa lo que devuelve. En Java cualquier interfaz sirve como tipo; aquí hay tres salidas:
> 1. **Genéricos**, lo que hace Taquilla: `AppState<R: CatalogRepository>`. Una copia compilada por tipo y llamadas estáticas.
> 2. **Un `enum`** con una variante por implementación, si son pocas y conocidas.
> 3. **Futuros en caja**: `Pin<Box<dyn Future<...> + Send>>` como tipo de retorno, lo que hace el crate `async-trait`. Admite `dyn` a cambio de una reserva de memoria por llamada.
>
> El reloj sí va como `Arc<dyn Clock>`: `Clock::now` no es asíncrono.

El estado y los *handlers* pasan a ser genéricos. [`AppState`](../../services/catalog/src/state.rs#L9-L21 "pub struct AppState") lleva el repositorio:

```rust
#[derive(Clone)]
pub struct AppState<R> {
    pub repo: R,
    pub clock: Arc<dyn Clock>,
}
```

y [`router`](../../services/catalog/src/api.rs#L30-L41 "pub fn router") elige la copia de cada *handler* con el *turbofish* `::<R>`:

```rust
pub fn router<R: CatalogRepository>(state: AppState<R>) -> Router {
    Router::new()
        .route("/shows", get(list_shows::<R>).post(create_show::<R>))
        // ...
}
```

El *handler* [`list_shows`](../../services/catalog/src/api.rs#L78-L98 "async fn list_shows") ya no pagina en memoria: pide la página al repositorio y espera.

```rust
let found = state.repo.search(&filter, number, size).await?;
```

### En memoria

[`MemoryRepository`](../../services/catalog/src/repository/memory.rs#L12-L17 "pub struct MemoryRepository") envuelve el catálogo de los capítulos 06 y 08. Nada en él espera: toma el cerrojo, busca y lo suelta. Por eso sus métodos no son `async fn`, sino que [devuelven `std::future::ready(...)`](../../services/catalog/src/repository/memory.rs#L33-L72 "impl CatalogRepository for MemoryRepository"), un futuro que ya está resuelto la primera vez que se consulta:

```rust
fn find(&self, id: ShowId) -> impl Future<Output = Result<Option<Show>, RepoError>> + Send {
    ready(self.read().map(|catalog| catalog.find(&id).cloned()))
}
```

Una `async fn` sin ningún `.await` construiría una máquina de estados para nada; Clippy lo avisa con `unused_async_trait_impl`.

## Consultas comprobadas al compilar

[`PgRepository`](../../services/catalog/src/repository/postgres.rs#L27-L32 "pub struct PgRepository") guarda un `PgPool`, que ya lleva un `Arc` dentro: clonar el repositorio comparte el mismo *pool*. Así es [`find`](../../services/catalog/src/repository/postgres.rs#L149-L161 "async fn find"):

```rust
let row = sqlx::query_as!(
    ShowRow,
    "select id, title, kind, city, venue, description from shows where id = $1",
    id.as_uuid()
)
.fetch_optional(&self.pool)
.await?;
```

**Qué comprueba `query_as!` al compilar.** Se conecta a la base (o lee `.sqlx/`), le pide a PostgreSQL que *prepare* la consulta y compara la respuesta con tu código. Detecta:

- columnas o tablas mal escritas y errores de sintaxis;
- parámetros de tipo incorrecto (`$1` es `uuid`, así que pasar un `&str` no compila);
- columnas que no encajan con los campos de `ShowRow`, en nombre, tipo o nulabilidad: `description` admite `null`, así que el campo debe ser `Option<String>`.

Lo que no puede saber, se le dice en el propio SQL:

```sql
select count(*) as "total!" ...                       -- "!": nunca es null
select layout as "layout: Json<Capacity>" ...          -- ": T": léelo como este tipo
```

`Json<Capacity>` hace que SQLx pase el `jsonb` por serde: la columna llega convertida en el `enum` del dominio.

### De fila a dominio

Las filas no se convierten directamente en tipos del dominio. Primero llegan a structs que son una copia exacta de la tabla ([`ShowRow`](../../services/catalog/src/repository/postgres.rs#L224-L234 "struct ShowRow"), [`SessionRow`](../../services/catalog/src/repository/postgres.rs#L290-L300 "struct SessionRow")), y después [`TryFrom`](../../services/catalog/src/repository/postgres.rs#L302-L322 "impl TryFrom<SessionRow> for Session") comprueba lo que SQL no expresa:

```rust
impl TryFrom<SessionRow> for Session {
    type Error = RepoError;

    fn try_from(row: SessionRow) -> Result<Self, Self::Error> {
        let Json(capacity) = row.layout;
        if u32::try_from(row.capacity).ok() != Some(capacity.total()) {
            return Err(RepoError::CorruptRow(format!(/* ... */)));
        }
        Ok(Self { id: SessionId::from_uuid(row.id), starts_at: row.starts_at, capacity })
    }
}
```

`kind` llega como texto y se convierte con el `FromStr` del capítulo 08. Si alguien cambia la base a mano y deja datos incoherentes, el servicio responde con un error 500 y lo anota en el log; no sirve datos corruptos.

### Búsqueda sin N+1

«N+1» es el nombre de un problema clásico de los ORM: una consulta trae N espectáculos y después se lanza otra por cada uno para traer sus sesiones. Son N+1 viajes a la base donde bastaban dos.

[`search`](../../services/catalog/src/repository/postgres.rs#L85-L147 "async fn search") resuelve todos los filtros con una sola sentencia: `($1::text is null or kind = $1)` hace que un criterio ausente lo acepte todo. Aplica la misma normalización que el catálogo en memoria, [`Filter::normalized`](../../crates/domain/src/catalog.rs#L35-L55 "pub fn normalized"), y compara con las columnas `*_key`.

Necesita dos consultas, el total y la página, y las lanza **a la vez** en dos conexiones del *pool*:

```rust
let (total, rows) = tokio::try_join!(count, rows)?;
```

Las filas de la página no son espectáculos completos, sino un [`ShowSummary`](../../services/catalog/src/repository.rs#L21-L45 "pub struct ShowSummary"): los campos del espectáculo, cuántas sesiones tiene y cuándo empieza la primera, que es todo lo que enseña un listado. Lo calcula la misma consulta con un `cross join lateral`, que ejecuta el `count(*)` y el `min(starts_at)` una vez por espectáculo de la página, sobre el índice de `sessions`. Son dos consultas por página, tenga 1 o 100 espectáculos, y ninguna lee el aforo de las sesiones.

El detalle sí necesita las sesiones enteras. [`with_sessions`](../../services/catalog/src/repository/postgres.rs#L47-L81 "async fn with_sessions") las carga con una consulta, `where show_id = any($1)`, y las reparte con un `HashMap` de id a posición: sirve igual para un espectáculo que para cien. Con una colección perezosa de JPA serían 1 + N consultas si nadie pone un `JOIN FETCH`.

> Hasta la versión 1.3.0 el listado también pasaba por `with_sessions` y eran tres consultas. El [capítulo 17](17-rendimiento-cierre.md#dos-arreglos-después-de-medir) cuenta qué se midió para cambiarlo.

## Transacciones

[`publish`](../../services/catalog/src/repository/postgres.rs#L163-L221 "async fn publish(&self, show: Show)") inserta el espectáculo y sus sesiones **todo o nada**:

```rust
let mut tx = self.pool.begin().await?;

let inserted = sqlx::query!("insert into shows (...) values (...) on conflict (id) do nothing", ...)
    .execute(&mut *tx)
    .await?;
if inserted.rows_affected() == 0 {
    return Err(PublishError::AlreadyExists(show.id).into());
}

sqlx::query!("insert into sessions (...) select ... from unnest($2::uuid[], ...)", ...)
    .execute(&mut *tx)
    .await?;

tx.commit().await?;
```

```mermaid
flowchart LR
    begin["pool.begin()<br/>tx nace"] --> q1["insert show"] --> q2["insert sessions"] --> commit["tx.commit()"]
    commit --> done(["cambios guardados"])
    q1 -. "un ? devuelve el error" .-> drop["tx sale de ámbito<br/>sin commit"]
    q2 -. "un ? devuelve el error" .-> drop
    drop --> rollback(["Drop hace rollback:<br/>no queda nada"])
```

- **No hay `rollback` explícito.** Si la función sale antes del `commit` (con `?`, con `return` o por un *panic*), `tx` se suelta y su `Drop` deshace la transacción. Es RAII, como el guardia de un cerrojo (capítulo 08). La anotación `@Transactional` se convierte en un valor con dueño.
- **`&mut *tx`.** `tx` es una `Transaction`, que se desreferencia a la conexión que usa. `*tx` es esa conexión y `&mut *tx` la presta de forma mutable solo para esta llamada. Así `tx` sigue disponible para la siguiente consulta y para el `commit`.
- **`on conflict (id) do nothing`** convierte un id repetido en «0 filas afectadas», más fácil de leer que interpretar el código de error `23505`.
- **`unnest`** convierte arrays paralelos en filas: todas las sesiones entran en una sola sentencia, como un *batch insert* de JDBC.

Antes de abrir la transacción, el repositorio llama a [`validate`](../../crates/domain/src/repository.rs#L72-L84 "pub fn validate"), la regla del dominio del capítulo 05 extraída a una función: la base en memoria y la de PostgreSQL rechazan exactamente lo mismo.

> [!TIP]
> Una transacción mantiene una conexión ocupada y bloqueos tomados. Nunca hagas una llamada de red (un pago, otro servicio) dentro de una.

## Errores

[`RepoError`](../../services/catalog/src/repository.rs#L71-L90 "pub enum RepoError") distingue lo que es culpa del cliente de lo que no, y [su conversión a `ApiError`](../../services/catalog/src/error.rs#L88-L98 "impl From<RepoError> for ApiError") decide el código HTTP:

| `RepoError` | HTTP |
|-------------|------|
| `Publish(EmptyTitle \| EmptyCity)` | 422 |
| `Unsupported` (válido para el dominio pero imposible de guardar) | 422 |
| `Publish(AlreadyExists)`, `Database`, `CorruptRow`, `Poisoned` | 500, con el detalle solo en el log |

## Arranque

[`main`](../../services/catalog/src/main.rs#L54-L111 "async fn main()") elige el almacenamiento por configuración. Con `DATABASE_URL`, abre el *pool*, aplica migraciones, carga la semilla si la base está vacía y sirve sobre PostgreSQL. Sin ella, sirve desde memoria como en el capítulo 10. Son dos tipos distintos, así que hay dos llamadas a la función genérica [`serve`](../../services/catalog/src/main.rs#L149-L171 "async fn serve<R"), una por rama.

[`connect`](../../services/catalog/src/main.rs#L113-L133 "async fn connect") dimensiona el *pool*:

```rust
PgPoolOptions::new()
    .max_connections(10)
    .acquire_timeout(Duration::from_secs(3))
```

Cada conexión de PostgreSQL es un proceso del servidor. El tamaño del *pool* depende de lo que aguante la base, no de cuántas tareas tengas: diez conexiones atienden miles de peticiones por segundo si las consultas son cortas. Con `acquire_timeout`, una petición que no consigue conexión falla a los tres segundos en vez de esperar sin límite.

## Tests contra una base real

[`tests/postgres.rs`](../../services/catalog/tests/postgres.rs#L1-L13 "//! The PostgreSQL repository") usa `#[sqlx::test]`. Cada test recibe un `PgPool` conectado a una base **recién creada** con las migraciones aplicadas, y la base se borra al terminar. Los tests no se ven entre sí y pueden ejecutarse en paralelo.

```rust
#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn publishes_a_show_with_its_sessions(pool: PgPool) {
```

Los tests llevan `#[ignore]` porque necesitan un servidor: `cargo test` funciona sin Docker, y se lanzan a propósito con `-- --ignored`. Cubren:

- [publicar con sesiones y leerlo](../../services/catalog/tests/postgres.rs#L90-L106 "async fn publishes_a_show_with_its_sessions");
- [buscar por ciudad sin distinguir mayúsculas](../../services/catalog/tests/postgres.rs#L115-L127 "async fn searches_by_city_ignoring_case") y [detalle inexistente](../../services/catalog/tests/postgres.rs#L108-L113 "async fn missing_show_is_none");
- [**paridad con la memoria**](../../services/catalog/tests/postgres.rs#L129-L161 "async fn finds_the_same_as_the_memory_repository"): varios filtros y páginas deben dar exactamente el mismo resultado con los dos repositorios;
- [que el catálogo anuncia cada espectáculo publicado](../../services/catalog/tests/postgres.rs#L209-L220 "async fn publishing_announces_the_show") (el evento del capítulo 14). El test de que el *constraint* rechaza la sobreventa vive ahora con la tabla, en [booking](../../services/booking/tests/inventory.rs#L138-L159 "async fn the_database_refuses_to_oversell");
- [que un fallo a mitad de `publish` no deja nada](../../services/catalog/tests/postgres.rs#L188-L200 "async fn a_failed_publish_leaves_nothing_behind") (*rollback*) y [que una fila corrupta se detecta](../../services/catalog/tests/postgres.rs#L222-L237 "async fn a_corrupt_row_is_reported");
- [la API del capítulo 10 sobre PostgreSQL](../../services/catalog/tests/postgres.rs#L239-L255 "async fn the_api_runs_on_postgres").

Los 14 tests HTTP del capítulo 10 siguen igual, ahora con `MemoryRepository`: no necesitan base de datos y tardan milisegundos.

## Compilar sin base de datos

`query!` necesita el esquema para compilar, y el CI no siempre tiene una base. La solución es guardar lo que las macros preguntarían:

```bash
cargo sqlx prepare --workspace -- --all-targets
```

Genera un JSON por consulta en [`.sqlx/`](../../.sqlx), que se sube al repositorio. Con `SQLX_OFFLINE=true`, o sin `DATABASE_URL`, las macros leen esos ficheros en lugar de conectarse. Si cambias una consulta y olvidas repetir `prepare`, no compila.

El [CI](../../.github/workflows/ci.yml#L45-L92 "  database:") tiene ahora un trabajo `database` con un PostgreSQL como servicio. Aplica las migraciones, comprueba con `cargo sqlx prepare --check` que `.sqlx/` está al día y lanza los tests ignorados. El trabajo `verify` compila en modo *offline*.

## Pruébalo tú

```bash
git switch feature/m11-sqlx
cargo install sqlx-cli --no-default-features --features postgres,rustls --locked
docker compose up -d postgres
export DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla
cargo test -p taquilla-catalog --test postgres -- --ignored
cargo run -p taquilla-catalog
curl -s 'localhost:3000/shows?city=madrid&size=2' | jq
docker compose exec postgres psql -U taquilla -c 'select title, city_key from shows'
```

Experimentos:

1. Cambia `title` por `titel` en la consulta de `find` y compila. Lee el error: viene de PostgreSQL, durante la compilación.
2. Quita el `!` de `"total!"`. ¿Qué tipo pasa a tener `total` y por qué deja de compilar?
3. En `publish`, añade `return Ok(());` justo antes de `tx.commit()`. ¿Qué devuelve después `GET /shows/{id}`?
4. Cambia `max_connections(10)` por `max_connections(1)` y lanza una búsqueda. `try_join!` necesita dos conexiones: ¿qué pasa?
5. Escribe una migración `0003` que añada un índice a `shows (kind)` y comprueba con `sqlx migrate info` que se aplica una sola vez.

## Comprueba lo que sabes

```quiz
? ¿Qué necesita `query!` para comprobar una consulta al compilar?
- [ ] Nada: analiza el SQL por su cuenta
- [x] Una base con el esquema (`DATABASE_URL`) o los metadatos guardados en `.sqlx/`
- [ ] Que el struct de destino implemente `FromRow`
> PostgreSQL prepara la consulta y describe parámetros y columnas. Sin base ni `.sqlx/`, no compila.

? Una función hace `let mut tx = pool.begin().await?;`, inserta una fila y retorna con `?` por un error antes del `commit`. ¿Qué pasa con la fila?
- [ ] Queda guardada: no hubo `rollback`
- [x] Se deshace: al soltar `tx` sin `commit`, SQLx hace *rollback*
- [ ] Queda bloqueada hasta que alguien llame a `rollback`
> La transacción es un valor con dueño. Su `Drop` deshace lo que no se confirmó.

? ¿Por qué se escribe `.execute(&mut *tx)` y no `.execute(tx)`?
- [ ] Por estilo
- [x] Para prestar la conexión de la transacción solo para esa llamada sin mover `tx`, que se necesita después para el `commit`
- [ ] Porque `tx` no implementa `Executor`
> `*tx` desreferencia a la conexión y `&mut` la presta. Pasar `tx` lo movería.

? ¿Por qué `CatalogRepository` no se puede usar como `Arc<dyn CatalogRepository>`?
- [ ] Porque tiene genéricos
- [x] Porque cada implementación devuelve un tipo de futuro distinto, y `dyn` necesita una firma común
- [ ] Porque no implementa `Debug`
> Las salidas son los genéricos (lo que usa Taquilla), un `enum` o futuros en caja.

? El código ya comprueba el aforo antes de vender. ¿Para qué sirve un *constraint* como `sold_within_capacity`?
- [ ] Para nada: es redundante
- [x] Es la red de seguridad frente a fallos del código, accesos directos a la base y carreras entre procesos
- [ ] Para que las consultas sean más rápidas
> La base es el único sitio que ven todas las réplicas a la vez. El capítulo 12 se apoya en ella.
```

## Autoevaluación

- [ ] Explico qué comprueba `query!` al compilar y qué necesita para hacerlo.
- [ ] Sé qué le pasa a una transacción si la función retorna con `?` antes del `commit`.
- [ ] Sé por qué se escribe `&mut *tx` al ejecutar dentro de una transacción.
- [ ] Justifico por qué existe el *constraint* de aforo aunque el código ya lo compruebe.
- [ ] Explico por qué una `async fn` en un *trait* no admite `dyn` y cuáles son las salidas.

## Trampas habituales

- Compilar sin base de datos y sin haber ejecutado `cargo sqlx prepare`.
- Un *pool* demasiado grande: cada conexión es un proceso de PostgreSQL. Se dimensiona según la base, no según las tareas.
- Convertir filas directamente en tipos del dominio y dejar pasar datos inválidos sin comprobarlos.
- Transacciones largas que incluyen llamadas de red.
- Una consulta por cada elemento de una lista (N+1). Usa `= any($1)`.
- Editar una migración ya aplicada: el *checksum* no coincide y el servicio no arranca.

## Para profundizar

- [Documentación de SQLx](https://docs.rs/sqlx): `query!`, `query_as!`, `Transaction`, `migrate!` y `sqlx::test`.
- [Bloqueos explícitos en PostgreSQL](https://www.postgresql.org/docs/current/explicit-locking.html), para el capítulo 12.
- *Effective Rust*, ítem 12: genéricos frente a *trait objects*.
- [Async fn in traits](https://blog.rust-lang.org/2023/12/21/async-fn-rpit-in-traits/), el anuncio de su estabilización, con la explicación de `Send`.
- *Zero To Production in Rust*, capítulos de base de datos y tests de integración.

---

Anterior: [10 · API REST con Axum](10-api-rest-axum.md) · [Índice](README.md) · Siguiente: [12 · Concurrencia y consistencia](12-concurrencia-reservas.md)
