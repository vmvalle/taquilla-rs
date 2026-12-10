# 6 · Referencia rápida

<!-- course: summary="Puertos, variables de entorno, comandos y solución de problemas de Taquilla, en una sola página para consultar." -->

Todo lo que se consulta una y otra vez, en una página. Las explicaciones están en las guías [1](01-puesta-en-marcha.md) a [5](05-monitorizacion.md).

## Puertos

| Puerto | Quién | Qué | En el compose |
|--------|-------|-----|---------------|
| 3000 | `catalog` | REST del catálogo, `/health`, `/ready`, `/metrics` | Publicado |
| 8080 | `gateway` | REST y SSE públicos de reservas, `/health`, `/ready`, `/metrics` | Publicado |
| 3002 | `tickets` | REST de entradas y validación, `/health`, `/ready`, `/metrics` | Publicado |
| 50051 | `booking` | gRPC | Publicado |
| 9091 | `booking` | `/health`, `/ready`, `/metrics` | Publicado |
| 9092 | `payments` | `/health`, `/ready`, `/metrics` | Publicado |
| 9093 | `notifications` | `/health`, `/ready`, `/metrics` | Publicado |
| 5432 | PostgreSQL | Base `taquilla` (y `bench` para carga); usuario y contraseña `taquilla` | Publicado |
| 4222 | NATS | Clientes | Publicado |
| 8222 | NATS | Monitor HTTP (`/jsz`, `/varz`, `/healthz`) | Publicado |
| 9090 | Prometheus | Interfaz y API | Publicado |
| 16686 | Jaeger | Interfaz | Publicado |
| 4317 | Jaeger | Recepción de trazas OTLP por gRPC | Solo dentro de la red de Docker |
| 3100 | `bench/java-catalog` | La versión Spring Boot del catálogo | Fuera del compose |
| 3200 | `examples/profile.rs` | El catálogo con perfilador | Fuera del compose |

## Variables de entorno

Una variable **vacía** cuenta como ausente. Los servicios no leen `.env`: hay que exportarlas (`set -a; source .env; set +a`).

### Comunes

| Variable | Por defecto | Efecto |
|----------|-------------|--------|
| `DATABASE_URL` | Ninguno | PostgreSQL. También la usan `sqlx-cli`, las macros `query!` al compilar y `#[sqlx::test]` |
| `NATS_URL` | Ninguno | El bus de eventos |
| `RUST_LOG` | `info` | Filtro de logs: `nivel,módulo=nivel` |
| `LOG_FORMAT` | Texto | `json`: una línea JSON por evento |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | Ninguno (trazas apagadas) | Dónde enviar los *spans*, por ejemplo `http://localhost:4317` |
| `SQLX_OFFLINE` | `false` | `true`: compilar con los metadatos de `.sqlx/` en lugar de conectarse a la base |

### Por servicio

| Servicio | Variable | Por defecto | Obligatoria | Efecto |
|----------|----------|-------------|-------------|--------|
| `catalog` | `CATALOG_ADDR` | `0.0.0.0:3000` | | Dónde escucha |
| | `CATALOG_SEED` | `data/seed.json` | | Catálogo con el que se siembra una base vacía |
| | `DATABASE_URL` | | No: sin ella, en memoria | |
| | `NATS_URL` | | No: sin ella, los eventos esperan en `outbox` | |
| `booking` | `DATABASE_URL` | | **Sí** | |
| | `BOOKING_ADDR` | `0.0.0.0:50051` | | Dónde escucha gRPC |
| | `ADMIN_ADDR` | `0.0.0.0:9091` | | Salud y métricas |
| | `BOOKING_STRATEGY` | `atomic` | | `atomic`, `pessimistic` u `optimistic` |
| | `NATS_URL` | | No: sin ella no hay saga | |
| `gateway` | `GATEWAY_ADDR` | `0.0.0.0:8080` | | Dónde escucha |
| | `BOOKING_URL` | `http://127.0.0.1:50051` | | Dónde está `booking` |
| | `BOOKING_DEADLINE_MS` | `2000` | | Tiempo máximo de una llamada a `booking` |
| `payments` | `DATABASE_URL`, `NATS_URL` | | **Sí** | |
| | `PAYMENTS_TIMEOUT_MS` | `2000` | | Tiempo máximo de un cobro |
| | `PAYMENTS_CONCURRENCY` | `8` | | Cobros simultáneos |
| | `ADMIN_ADDR` | `0.0.0.0:9092` | | Salud y métricas |
| `tickets` | `DATABASE_URL`, `NATS_URL` | | **Sí** | |
| | `TICKETS_KEYS` | | **Sí** | Claves de firma `id:hex,id:hex`; la primera firma, todas validan. Genera una con `openssl rand -hex 32` |
| | `TICKETS_ADDR` | `0.0.0.0:3002` | | Dónde escucha |
| `notifications` | `DATABASE_URL`, `NATS_URL` | | **Sí** | |
| | `ADMIN_ADDR` | `0.0.0.0:9093` | | Salud y métricas |

### De las herramientas

| Variable | Quién | Por defecto | Efecto |
|----------|-------|-------------|--------|
| `BOOKING_STRATEGY` | `bench/load/opening.sh` | `atomic` | Estrategia de la prueba |
| `PROFILE_SECONDS`, `PROFILE_OUTPUT` | `examples/profile.rs` | `30`, `catalog.folded` | Duración y fichero del perfil |
| `PORT`, `JDBC_URL` | `bench/java-catalog` | `3100`, base `bench` | Puerto y base de la versión Java |

## Comandos

### Infraestructura

| Para | Comando |
|------|---------|
| Levantar PostgreSQL y NATS | `docker compose up -d postgres nats` |
| Levantar todo | `docker compose up -d --build` |
| Ver el estado | `docker compose ps` |
| Seguir logs | `docker compose logs -f booking payments` |
| Reconstruir un servicio | `docker compose up -d --build booking` |
| Parar, conservando datos | `docker compose down` |
| Parar y borrar datos | `docker compose down -v` |
| Consola SQL | `docker compose exec postgres psql -U taquilla -d taquilla` |
| Aplicar migraciones | `sqlx migrate run` |
| Regenerar `.sqlx/` | `cargo sqlx prepare --workspace -- --all-targets` |

### Compilar y ejecutar

| Para | Comando |
|------|---------|
| Cargar `.env` en el shell | `set -a; source .env; set +a` |
| Compilar todo | `cargo build --workspace` |
| Compilar sin base de datos | `SQLX_OFFLINE=true cargo build --workspace` |
| Compilar para medir | `cargo build --release -p taquilla-catalog -p taquilla-booking -p taquilla-gateway` |
| Arrancar un servicio | `cargo run -p taquilla-<servicio>` |
| Sonda de salud de un servicio | `cargo run -p taquilla-<servicio> -- --health` (código de salida 0 si está listo) |
| Explorar gRPC | `grpcurl -plaintext localhost:50051 list` |

### Calidad

| Para | Comando |
|------|---------|
| Pruebas rápidas | `cargo test --workspace` |
| Pruebas con PostgreSQL y NATS | `cargo test --workspace -- --ignored` |
| Todas | `cargo test --workspace -- --include-ignored` |
| Un crate, una prueba | `cargo test -p taquilla-domain money` |
| Formato | `cargo fmt --all` (`--check` para solo comprobar) |
| *Lints* | `cargo clippy --workspace --all-targets -- -D warnings` |
| Documentación de la API | `cargo doc --workspace --no-deps --open` |
| Dependencias | `cargo deny check advisories licenses bans sources` |
| Cobertura | `cargo llvm-cov --workspace --summary-only` |

### Rendimiento

| Para | Comando |
|------|---------|
| Micro-benchmarks | `cargo bench -p taquilla-domain --bench domain` |
| Carga de lectura | `oha -z 15s -c 64 'http://127.0.0.1:3000/shows?city=madrid'` |
| Apertura de venta | `bench/load/opening.sh 3000 2 1000` |
| Apertura sobre el sistema completo | `python3 bench/load/opening.py --session <id> --requests 2000` |
| Perfil de CPU | `cargo run --profile profiling -p taquilla-catalog --example profile` |
| Dibujar el *flamegraph* | `inferno-flamegraph < catalog.folded > flamegraph.svg` |
| Cola de cada consumidor | `curl -s 'localhost:8222/jsz?consumers=1'` |
| Recursos por contenedor | `docker stats --no-stream` |

### Documentación

| Para | Comando |
|------|---------|
| Recalcular los enlaces al código | `cargo run -p course-site -- sync` |
| Comprobarlos (lo que hace el CI) | `cargo run -p course-site -- sync --check` |
| Generar la web en `site-dist/` | `cargo run -p course-site -- build` |
| Verla | `python3 -m http.server -d site-dist 8000` y abre <http://localhost:8000> |

## API de un vistazo

| Servicio | Método y ruta | Notas |
|----------|---------------|-------|
| `catalog` :3000 | `GET /shows` | `city`, `kind`, `q`, `page`, `size` |
| | `GET /shows/{id}` | |
| | `GET /shows/{id}/sessions` | |
| | `POST /shows` | Publica espectáculo y sesiones |
| `gateway` :8080 | `POST /bookings` | Cabecera `idempotency-key` obligatoria. `201` nueva, `200` repetida, `409` sin aforo |
| | `GET /bookings/{id}` | `pending`, `paid`, `issued`, `cancelled`, `expired` |
| | `DELETE /bookings/{id}` | `409` si ya no se puede cancelar |
| | `GET /sessions/{id}/availability` | SSE |
| `tickets` :3002 | `GET /bookings/{id}/tickets` | Entradas con su código firmado |
| | `GET /tickets/{id}/qr.svg` | El QR |
| | `POST /tickets/validate` | `{"code": "..."}`. `200` entra, `409` ya usada |
| `booking` :50051 | gRPC `taquilla.booking.v1.Booking` | `ReserveTickets`, `GetBooking`, `ConfirmPayment`, `CancelBooking`, `WatchAvailability` |

## Solución de problemas

### Al compilar

| Síntoma | Causa | Arreglo |
|---------|-------|---------|
| `relation "..." does not exist` | `DATABASE_URL` apunta a una base sin migraciones | `sqlx migrate run`, o `SQLX_OFFLINE=true` |
| `error communicating with database` | `DATABASE_URL` definida, PostgreSQL parado | `docker compose up -d postgres`, o `SQLX_OFFLINE=true` |
| `SQLX_OFFLINE=true but there is no cached data for this query` | Cambiaste una consulta sin regenerar `.sqlx/` | `cargo sqlx prepare --workspace -- --all-targets` |
| `Could not find protoc` | Falta `protoc` | Instálalo, o `export PROTOC=/ruta/a/protoc` |
| `package requires rustc 1.95` | Toolchain antiguo | `rustup update stable` |
| `clippy` falla en código que no tocaste | Tu `stable` no es el del CI | `rustup update stable` |
| Recompila todo sin motivo | Cambió `RUSTFLAGS`, o alternas entre `SQLX_OFFLINE` y en línea | Mantén el mismo entorno en la sesión |

### Al arrancar

| Síntoma | Causa | Arreglo |
|---------|-------|---------|
| `missing environment variable DATABASE_URL` | El servicio no lee `.env` | `set -a; source .env; set +a` |
| `Address already in use` | El puerto lo ocupa otro proceso, a menudo el mismo servicio en Docker | `docker compose ps`; para el contenedor o cambia `*_ADDR` |
| `port is already allocated` al levantar el compose | Un PostgreSQL, NATS o servicio nativo ya usa ese puerto | Para el proceso local |
| `/ready` responde `503 not ready: postgres` | El servicio no alcanza la base | `docker compose ps postgres` |
| `/ready` responde `503 not ready: nats` | NATS parado o `NATS_URL` incorrecta | `docker compose up -d nats` |
| Un contenedor queda `(unhealthy)` o reiniciándose | No arranca: suele faltar una variable | `docker compose logs <servicio>` |
| `docker compose up --build` tarda muchísimo | Primera construcción: compila todas las dependencias | Normal la primera vez; después usa la caché de capas |
| `no space left on device` al construir | Caché de Docker llena | `docker builder prune` |

### Al usarlo

| Síntoma | Causa | Arreglo |
|---------|-------|---------|
| `POST /bookings` responde `400 the Idempotency-Key header is required` | Falta la cabecera | Añade `-H 'idempotency-key: <algo único>'` |
| `POST /bookings` responde `404` para una sesión que el catálogo sí lista | `booking` no la tiene en su inventario: se publicó sin NATS, o `booking` no ha procesado el evento | Arranca `catalog` y `booking` con `NATS_URL`; mira `taquilla_outbox_pending` en `catalog` |
| `POST /bookings` responde `503` o `504` | El `gateway` no alcanza a `booking`, o este tarda más de `BOOKING_DEADLINE_MS` | `curl localhost:9091/ready`; revisa `BOOKING_URL` |
| La reserva se queda en `pending` | `payments` parado o con cola; o `booking` sin `NATS_URL` | `curl -s 'localhost:8222/jsz?consumers=1'`; logs de `payments` |
| La reserva acaba `cancelled` sin que la canceles | La pasarela simulada rechaza una de cada diez | Es el comportamiento previsto: la compensación de la saga |
| La reserva pasa a `expired` | Nadie la cobró en 10 minutos | Revisa `payments` |
| `POST /tickets/validate` responde `409` | La entrada ya se usó | Previsto: solo entra una vez |
| Las mismas peticiones devuelven la misma reserva | Repites la `idempotency-key` | Usa una clave nueva por compra |

### En las pruebas y la carga

| Síntoma | Causa | Arreglo |
|---------|-------|---------|
| `0 passed; N ignored` | Falta `-- --ignored` | Añádelo |
| Las pruebas `--ignored` fallan al conectar | Infraestructura parada o variables sin exportar | `docker compose up -d postgres nats` y carga `.env` |
| `taquilla_events_total{outcome="dead_lettered"}` crece tras ejecutar pruebas | Eventos de las pruebas en el *stream* compartido | `docker compose down -v` para empezar limpio |
| `opening.sh` no imprime nada | Falta la base `bench`, falta compilar en `release`, o puertos ocupados por el compose | [Guía 4](04-pruebas-de-carga.md#problemas-frecuentes) |
| `rate(...)` vacío en Prometheus | Ráfaga más corta que el intervalo de lectura | Usa los totales o una carga más larga |

### Empezar de cero

Cuando nada cuadra, esto devuelve el entorno al estado inicial sin tocar el código:

```bash
docker compose down -v                  # fuera contenedores y datos
docker compose up -d postgres nats      # infraestructura limpia
set -a; source .env; set +a
sqlx migrate run                        # esquema
cargo build --workspace                 # y, si dudas de la caché de compilación: cargo clean (recompila todo)
```
