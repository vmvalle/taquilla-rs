# 3 · Ejecutar las pruebas

<!-- course: summary="Qué pruebas hay, qué infraestructura necesita cada grupo, cómo lanzar una sola, y cómo reproducir en local cada comprobación del CI." -->

Taquilla tiene **222 pruebas** más los *doctests*. Están separadas en dos grupos por lo que necesitan para ejecutarse:

| Grupo | Cuántas | Necesitan | Comando |
|-------|---------|-----------|---------|
| Rápidas: unitarias, de integración en memoria y *doctests* | 178 + 86 *doctests* | Nada (solo compilar) | `cargo test --workspace` |
| Con infraestructura, marcadas `#[ignore]` | 44 | PostgreSQL y, algunas, NATS | `cargo test --workspace -- --ignored` |

La separación es deliberada: `cargo test` debe funcionar en cualquier máquina, sin Docker, en menos de un minuto. Las pruebas que hablan con una base de datos real se piden aparte.

## La pirámide

```mermaid
flowchart TB
    saga["<b>Saga de punta a punta</b> · 7<br/>los cuatro consumidores + NATS + PostgreSQL<br/>tests/saga"]
    infra["<b>Integración con infraestructura</b> · 37<br/>SQL real, concurrencia real, gRPC real, JetStream real<br/>services/*/tests, crates/events/tests"]
    api["<b>Integración en memoria</b> · 31<br/>el Router de Axum sin red, el gateway con un booking falso<br/>services/*/tests"]
    unit["<b>Unitarias, de propiedades y doctests</b> · 147 + 86<br/>dominio puro, sin I/O<br/>src/**/*.rs"]
    saga --- infra --- api --- unit
```

## Pruebas rápidas

```bash
cargo test --workspace
```

Tarda unos 40 segundos con el proyecto ya compilado. Al final de cada bloque verás una línea como:

```text
test result: ok. 73 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
```

Las que aparecen como `ignored` son las del segundo grupo: no han fallado, se han saltado.

Qué cubren:

| Crate | Pruebas | Qué comprueban |
|-------|---------|----------------|
| `taquilla-domain` | 73 unitarias, 5 de integración, 36 *doctests* | Dinero, aforos, precios, máquina de estados de la reserva, búsqueda. Incluye pruebas de propiedades con `proptest` |
| `taquilla-basics` | 24 unitarias, 46 *doctests* | Cada bloque de código del [capítulo 00](../curso/00-fundamentos.md) se compila y se ejecuta |
| `taquilla-catalog` | 14 de API | El `Router` completo en memoria: filtros, paginación, errores 400, 404 y 422 |
| `taquilla-gateway` | 9 | REST a gRPC contra un `booking` falso: códigos de estado, idempotencia, SSE |
| `taquilla-booking` | 7 | Traducción de errores a códigos gRPC, contador atómico de plazas que nunca sobrevende, nombres de estrategia |
| `taquilla-events` | 6 | Serialización de los sobres, política de reintentos |
| `taquilla-payments` | 10 | Pasarela simulada, cola acotada, límite de tiempo |
| `taquilla-service` | 7 | Configuración, `/ready` con una base inalcanzable, sonda `--health` |
| `taquilla-tickets`, `taquilla-notifications` | 6 | Firma HMAC de las entradas, textos de los avisos |
| `course-site` | 17 | La herramienta que genera la web: enlaces, anclas y cuestionarios |

### Lanzar solo una parte

```bash
cargo test -p taquilla-domain                        # un crate
cargo test -p taquilla-domain money                  # las pruebas cuyo nombre contiene "money"
cargo test -p taquilla-catalog --test api            # un fichero de tests/ (aquí, tests/api.rs)
cargo test -p taquilla-domain --lib                  # solo las unitarias, sin doctests
cargo test -p taquilla-domain --doc                  # solo los doctests
cargo test -p taquilla-domain -- --nocapture         # deja ver los println! de las pruebas
cargo test -p taquilla-domain -- --test-threads=1    # una detrás de otra
cargo test --workspace --no-run                      # solo compila las pruebas
```

Todo lo que va **después de `--`** son opciones del ejecutable de pruebas, no de `cargo`.

## Pruebas con PostgreSQL y NATS

Requisitos:

```bash
docker compose up -d postgres nats      # los dos (healthy)
set -a; source .env; set +a             # DATABASE_URL y NATS_URL en el entorno
```

Y a ejecutar, crate a crate (lo que hace el CI) o todo de una vez:

```bash
cargo test -p taquilla-catalog --test postgres -- --ignored   # 10 · repositorio SQL del catálogo
cargo test -p taquilla-booking -- --ignored                   # 19 · concurrencia, gRPC, eventos e inventario
cargo test -p taquilla-events -- --ignored                    #  6 · outbox, consumidores y NATS JetStream
cargo test -p taquilla-tickets -- --ignored                   #  2 · emisión y validación en la puerta
cargo test -p taquilla-saga-tests -- --ignored                #  7 · la saga completa

cargo test --workspace -- --ignored            # las 44 de una vez
cargo test --workspace -- --include-ignored    # las 222: rápidas y con infraestructura
```

| Opción | Ejecuta |
|--------|---------|
| (ninguna) | Solo las no ignoradas |
| `-- --ignored` | **Solo** las ignoradas |
| `-- --include-ignored` | Todas |

### Qué comprueba cada grupo

| Fichero | Pruebas | Qué demuestran |
|---------|---------|----------------|
| [`services/catalog/tests/postgres.rs`](../../services/catalog/tests/postgres.rs) | 10 | El repositorio PostgreSQL se comporta igual que el de memoria; publicar un espectáculo escribe su evento en la misma transacción, y un fallo no deja nada a medias |
| [`services/booking/tests/concurrency.rs`](../../services/booking/tests/concurrency.rs) | 9 | **No se sobrevende**: cientos de compradores a la vez con cada una de las tres estrategias; la misma clave de idempotencia reserva una vez; las reservas caducadas devuelven sus plazas |
| [`services/booking/tests/grpc.rs`](../../services/booking/tests/grpc.rs) | 4 | Un servidor gRPC real en un puerto libre: reservar, pagar, cancelar, y el *stream* de disponibilidad |
| [`services/booking/tests/events.rs`](../../services/booking/tests/events.rs) | 2 | Cada cambio de una reserva escribe su evento en el *outbox* |
| [`services/booking/tests/inventory.rs`](../../services/booking/tests/inventory.rs) | 4 | El inventario se llena con `ShowPublished`, es idempotente, y la base rechaza vender de más (restricción `CHECK`) |
| [`crates/events/tests/outbox.rs`](../../crates/events/tests/outbox.rs) | 4 | Una transacción revertida no deja evento; un duplicado se aplica una vez; el *relay* aguanta con el bus caído y publica en orden |
| [`crates/events/tests/nats.rs`](../../crates/events/tests/nats.rs) | 1 | Con JetStream real: cada evento llega una vez y los venenosos acaban en la cola de mensajes muertos |
| [`crates/events/tests/concurrency.rs`](../../crates/events/tests/concurrency.rs) | 1 | Un consumidor lento procesa varios eventos a la vez, hasta su límite |
| [`services/tickets/tests/api.rs`](../../services/tickets/tests/api.rs) | 2 | Una entrada firmada entra una vez; una falsificada, ninguna |
| [`tests/saga/tests/saga.rs`](../../tests/saga/tests/saga.rs) | 6 | La saga con duplicados, eventos desordenados, cobro rechazado (compensación) y emisión imposible (reembolso) |
| [`tests/saga/tests/restart.rs`](../../tests/saga/tests/restart.rs) | 1 | Un consumidor que se cae a mitad retoma donde lo dejó al volver |

### Cómo se aíslan

Las pruebas de base usan `#[sqlx::test]`: **cada prueba recibe una base de datos nueva**, creada y borrada automáticamente dentro del mismo servidor, con las migraciones aplicadas. Por eso pueden ejecutarse en paralelo y no tocan tus datos de desarrollo: la base `taquilla` queda intacta.

Con NATS no existe ese aislamiento: todas comparten el *stream* `TAQUILLA` del servidor.

> [!WARNING]
> Dos consecuencias de compartir NATS:
>
> - [`crates/events/tests/nats.rs`](../../crates/events/tests/nats.rs) **vacía el stream** al empezar. No la lances mientras haces una demo con los servicios en marcha.
> - Las pruebas dejan eventos en el *stream* que hablan de reservas que solo existieron en sus bases temporales. Si después arrancas los servicios contra ese mismo NATS, `booking` los recibirá, no encontrará la reserva, reintentará cinco veces y los mandará a la cola de mensajes muertos. Verás `taquilla_events_total{outcome="dead_lettered"}` distinto de cero: es ruido de las pruebas, no un fallo. Para empezar limpio: `docker compose down -v && docker compose up -d postgres nats`.

## Reproducir el CI en local

El [CI](../../.github/workflows/ci.yml) ejecuta cinco *jobs*. Tres bloquean el *merge* (`verify`, `database`, `deny`) y dos son informativos (`images`, `coverage`).

```mermaid
flowchart LR
    push(["push o pull request"]) --> verify["<b>verify</b><br/>formato, clippy, tests,<br/>docs, enlaces del curso, web"]
    push --> database["<b>database</b><br/>migraciones, .sqlx al día,<br/>tests --ignored"]
    push --> deny["<b>deny</b><br/>vulnerabilidades,<br/>licencias, orígenes"]
    push -.-> images["images<br/>(informativo)"]
    push -.-> coverage["coverage<br/>(informativo)"]
```

### `verify`

El CI lo ejecuta **sin base de datos** (`SQLX_OFFLINE=true`) y con los avisos convertidos en errores:

```bash
export SQLX_OFFLINE=true RUSTFLAGS="-D warnings"
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo run -q -p course-site -- sync --check
cargo run -q -p course-site -- build
unset SQLX_OFFLINE RUSTFLAGS
```

| Paso | Si falla | Arreglo |
|------|----------|---------|
| `cargo fmt --all --check` | Hay código sin formatear | `cargo fmt --all` |
| `cargo clippy ... -D warnings` | Un *lint* (el workspace activa `clippy::pedantic`) | Corregir el aviso; como último recurso, `#[allow(...)]` con un comentario que lo justifique |
| `cargo doc` | Enlace roto en la documentación, o falta documentar algo público | Corregir el comentario `///` |
| `course-site sync --check` | Un enlace del curso o de estas guías apunta a líneas que se han movido | `cargo run -p course-site -- sync` lo reescribe solo |
| `course-site build` | El Markdown no se puede convertir en web | Leer el mensaje: nombra el fichero |

> [!TIP]
> `RUSTFLAGS="-D warnings"` cambia las opciones del compilador y obliga a recompilar todo el workspace. Si no quieres pagar ese precio en local, omítelo: `cargo clippy ... -- -D warnings` ya detecta casi lo mismo.

### `database`

```bash
docker compose up -d postgres nats
set -a; source .env; set +a
sqlx migrate run
cargo sqlx prepare --workspace --check -- --all-targets
cargo test --workspace -- --ignored
```

`cargo sqlx prepare --check` comprueba que los metadatos de [`.sqlx/`](../../.sqlx) corresponden a las consultas del código y al esquema actual. **Cada vez que cambies una consulta `sqlx::query!` o una migración**, regenera y sube el resultado:

```bash
cargo sqlx prepare --workspace -- --all-targets
git add .sqlx
```

### `deny`

```bash
cargo install cargo-deny --locked      # una vez
cargo deny check advisories licenses bans sources
```

Falla si una dependencia tiene un aviso de seguridad de [RustSec](https://rustsec.org), una licencia que [`deny.toml`](../../deny.toml) no permite, o un origen desconocido.

### `images` y `coverage`

```bash
docker build --build-arg SERVICE=gateway -t taquilla-gateway .     # una imagen
docker run --rm taquilla-gateway --version

cargo install cargo-llvm-cov --locked && rustup component add llvm-tools-preview
cargo llvm-cov --workspace --summary-only                          # cobertura de las pruebas rápidas
cargo llvm-cov --workspace --html -- --include-ignored             # informe en target/llvm-cov/html, con las de base
```

### Antes de abrir un *pull request*

La versión corta, que detecta casi todo lo que detecta el CI:

```bash
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings \
  && cargo test --workspace -- --include-ignored \
  && cargo run -q -p course-site -- sync --check
```

## Micro-benchmarks

No son pruebas (no pasan ni fallan), pero se lanzan parecido:

```bash
cargo bench -p taquilla-domain --bench domain                # todos: unos 2 minutos
cargo bench -p taquilla-domain --bench domain -- search      # solo los que contienen "search"
```

Cómo leer su salida y cómo comparar dos versiones está en la [guía 5](05-monitorizacion.md#micro-benchmarks-con-criterion).

## Problemas frecuentes

| Síntoma | Causa | Arreglo |
|---------|-------|---------|
| `0 passed; ... 10 ignored` y creías haber probado la base | Falta `-- --ignored` | Añádelo |
| `error returned from database: relation ... does not exist` al compilar las pruebas | Base sin migraciones | `sqlx migrate run` o `SQLX_OFFLINE=true` |
| `DATABASE_URL must be set` al ejecutar una prueba `--ignored` | `#[sqlx::test]` no encuentra la variable | `set -a; source .env; set +a` |
| `permission denied to create database` | El usuario de `DATABASE_URL` no puede crear bases | Usa el usuario `taquilla` del compose (es superusuario) |
| Una prueba de NATS se queda esperando y falla por tiempo | NATS sin JetStream, o parado | `docker compose up -d nats` (el compose ya pasa `-js`) |
| La prueba de `nats.rs` falla solo cuando lanzas todo a la vez con servicios arrancados | Los servicios consumen del mismo *stream* | Para los servicios durante las pruebas |
| `cargo sqlx prepare --check` falla sin que hayas tocado SQL | Versión de `sqlx-cli` distinta de la 0.9 | Reinstala con `--version "~0.9"` |
