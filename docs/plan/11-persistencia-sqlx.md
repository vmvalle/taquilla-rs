# 11 · Persistencia con SQLx

**Fase C · Datos y consistencia** · Tiempo estimado: 8-10 h · Dificultad para un dev Java: ★★☆

## Objetivo

Persistir el catálogo en PostgreSQL con SQLx: migraciones, pool de conexiones, consultas verificadas en compilación, transacciones explícitas, mapeo fila → dominio y tests con base de datos real.

## Conexión con Taquilla

`catalog` deja la memoria y pasa a Postgres. También se crea el esquema de `booking`, incluyendo la tabla *outbox* que usarás en el módulo 14. Y aparece una decisión de diseño: el repositorio pasa de síncrono a **asíncrono**.

## Lectura mínima

1. [Documentación de SQLx](https://docs.rs/sqlx) y su README: `query!`, `query_as!`, `FromRow`, `Pool`, transacciones y migraciones. SQLx **no es un ORM**: escribes SQL y el compilador lo contrasta con tu base de datos.
2. [Apartado de bloqueos explícitos de PostgreSQL](https://www.postgresql.org/docs/current/explicit-locking.html), para el módulo siguiente.
3. Effective Rust, ítem 12 (genéricos frente a objetos trait), para decidir cómo abstraer el repositorio.
4. *Zero To Production*, capítulos de base de datos y pruebas de integración, si lo tienes.

## Puente desde Java

| Java | Rust |
|------|------|
| JPA / Hibernate | SQLx: SQL explícito, sin ORM ni carga perezosa |
| `EntityManager` y entidades | Structs de fila (`FromRow`) y conversión explícita a dominio |
| HikariCP | `PgPool` (pool integrado) |
| Flyway / Liquibase | `sqlx migrate` (ficheros `.sql` numerados) |
| `@Transactional` | `let mut tx = pool.begin().await?; ...; tx.commit().await?` |
| Rollback por excepción | Rollback automático si `tx` se suelta sin `commit` |
| Detectar errores de SQL en ejecución | `query!` los detecta **al compilar** contra una base real |
| Testcontainers | `#[sqlx::test]` crea una base temporal por test; `testcontainers` para otros servicios |

Alternativas con otro estilo: SeaORM (ORM asíncrono) y Diesel (DSL de consultas). Aquí se usa SQLx para mantener el SQL visible.

## Concepto → Taquilla

Migraciones (`migrations/0001_catalogo.sql`):

```sql
create table espectaculos (
    id          uuid primary key,
    titulo      text not null,
    tipo        text not null check (tipo in ('concierto', 'deportivo', 'cine')),
    ciudad      text not null,
    recinto     text not null,
    creado_en   timestamptz not null default now()
);

create table sesiones (
    id              uuid primary key,
    espectaculo_id  uuid not null references espectaculos(id),
    inicio          timestamptz not null,
    capacidad       integer not null check (capacidad >= 0),
    vendidas        integer not null default 0,
    -- Red de seguridad: la base de datos impide la sobreventa aunque el código falle.
    constraint aforo_valido check (vendidas >= 0 and vendidas <= capacidad)
);

create index sesiones_espectaculo_idx on sesiones (espectaculo_id, inicio);
```

Tabla *outbox* para `booking` (`migrations/0002_booking.sql`; se usará en el módulo 14):

```sql
create table reservas (
    id          uuid primary key,
    sesion_id   uuid not null,
    cantidad    integer not null check (cantidad > 0),
    estado      text not null,
    expira_en   timestamptz,
    clave_idempotencia text unique,
    creado_en   timestamptz not null default now()
);

create table outbox (
    id           uuid primary key,
    subject      text not null,
    payload      jsonb not null,
    creado_en    timestamptz not null default now(),
    publicado_en timestamptz
);
```

Consulta verificada en compilación y transacción explícita:

```rust
pub async fn sesion_por_id(pool: &PgPool, id: Uuid) -> Result<Option<SesionRow>, sqlx::Error> {
    sqlx::query_as!(
        SesionRow,
        r#"select id, espectaculo_id, inicio, capacidad, vendidas
           from sesiones where id = $1"#,
        id
    )
    .fetch_optional(pool)
    .await
}

pub async fn publicar(pool: &PgPool, e: &Espectaculo, id: Uuid) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query!(
        "insert into espectaculos (id, titulo, tipo, ciudad, recinto) values ($1, $2, $3, $4, $5)",
        id, e.titulo, e.tipo.como_str(), e.ciudad, e.recinto
    )
    .execute(&mut *tx)
    .await?;
    // ...insertar sesiones y, más adelante, la fila de outbox en la MISMA transacción
    tx.commit().await?;
    Ok(())
}
```

Trait de repositorio asíncrono. Las `async fn` en traits son estables, pero **no son *dyn-compatibles***; usa un parámetro genérico en el estado:

```rust
pub trait RepoCatalogo: Clone + Send + Sync + 'static {
    async fn buscar(&self, f: &Filtro, pagina: usize, tam: usize) -> Result<Vec<Espectaculo>, RepoError>;
    async fn obtener(&self, id: Uuid) -> Result<Option<Espectaculo>, RepoError>;
    async fn guardar(&self, e: &Espectaculo) -> Result<Uuid, RepoError>;
}

#[derive(Clone)]
pub struct AppState<R: RepoCatalogo> { pub repo: R }

pub struct RepoPostgres { pool: PgPool }
pub struct RepoMemoria { /* el catálogo de los módulos 06 y 08 */ }
```

Con la misma abstracción, los tests de Axum usan `RepoMemoria` y producción `RepoPostgres`.

Conversión fila → dominio: implementa `TryFrom<EspectaculoRow> for Espectaculo` para validar lo que la base devuelva como texto (por ejemplo, el `tipo`).

Offline en CI: ejecuta `cargo sqlx prepare` para guardar los metadatos de las consultas en el repositorio; así compila sin base de datos disponible. Consulta el README de tu versión de SQLx para los detalles.

## Entregable

1. `docker-compose.yml` con Postgres y un fichero `.env` con `DATABASE_URL` para el desarrollo.
2. Migraciones de `catalog` y `booking` con `sqlx migrate`, ejecutadas al arrancar con `sqlx::migrate!()`.
3. `RepoPostgres` implementando `RepoCatalogo`. Reescribe `AppState` y los handlers del módulo 10 para usar el trait genérico.
4. Tests con `#[sqlx::test]`: crear espectáculo con sesiones, buscar por ciudad, detalle inexistente, y que el *constraint* `aforo_valido` rechaza `vendidas > capacidad`.
5. Los tests HTTP del módulo 10 siguen pasando con `RepoMemoria`.
6. `cargo sqlx prepare` ejecutado y verificado en el CI.
7. `git tag m11`.

## Autoevaluación

- [ ] Explicas qué comprueba `query!` en compilación y qué necesita para hacerlo.
- [ ] Sabes qué le pasa a una transacción si la función retorna con `?` antes de `commit`.
- [ ] Sabes por qué se usa `&mut *tx` al ejecutar dentro de una transacción.
- [ ] Puedes justificar por qué el *constraint* de aforo existe aunque el código ya lo compruebe.
- [ ] Sabes explicar por qué `async fn` en un trait no admite `dyn` y cuáles son las salidas.

## Trampas habituales

- Compilar sin base de datos disponible y sin metadatos preparados.
- Un pool demasiado grande: cada conexión de Postgres es costosa. Dimensiona según tu base, no según tus tareas.
- Mapear filas directamente al tipo de dominio y filtrar datos inválidos «a ojo».
- Transacciones largas que incluyen llamadas de red.

---

Anterior: [10 · API REST con Axum](10-api-rest-axum.md) · [Índice](README.md) · Siguiente: [12 · Concurrencia y consistencia](12-concurrencia-reservas.md)
