# taquilla-rs

Plataforma de venta de entradas (conciertos, deportes y cine) en Rust: REST con Axum, gRPC con Tonic, arquitectura dirigida por eventos con NATS y Postgres.

Es, ante todo, un **curso práctico de Rust para desarrolladores Java**: cada módulo añade una pieza al sistema y un capítulo que explica los conceptos con enlaces al código exacto.

- 📘 Curso en Markdown: [`docs/curso/`](docs/curso/README.md)
- 🏗️ Arquitectura: [`docs/curso/arquitectura.md`](docs/curso/arquitectura.md), los seis microservicios y cómo se comunican
- 🧰 Tecnologías: [`docs/curso/tecnologias.md`](docs/curso/tecnologias.md), qué es cada biblioteca y a qué se parece en Java
- 🌐 Web interactiva: <https://vmvalle.github.io/taquilla-rs/> (GitHub Pages)
- 🗺️ Plan de estudio original: [`docs/plan/`](docs/plan/README.md)
- 📐 Especificaciones (OpenSpec): [`openspec/`](openspec)
- 📝 [Changelog](CHANGELOG.md)
- 📊 [Informe de rendimiento](docs/informe-rendimiento.md) y [retrospectiva](docs/retrospectiva.md)

## Arranque rápido

Requisitos: [`rustup`](https://rustup.rs) (el toolchain se instala solo gracias a `rust-toolchain.toml`), `protoc` para generar el código gRPC (`apt install protobuf-compiler` o `brew install protobuf`) y Docker para PostgreSQL.

```bash
cargo run -p taquilla-catalog            # API REST del catálogo en http://localhost:3000 (en memoria)
docker compose up -d postgres            # PostgreSQL para desarrollo
DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla cargo run -p taquilla-catalog
cargo test -p taquilla-catalog --test postgres -- --ignored   # tests contra PostgreSQL (con DATABASE_URL)
cargo test -p taquilla-booking -- --ignored                    # reservas: concurrencia y gRPC contra PostgreSQL
cargo run -p taquilla-booking            # servicio interno de reservas (gRPC en :50051)
cargo run -p taquilla-gateway            # API pública REST + SSE en http://localhost:8080
cargo run -p taquilla-payments --example charge_queue   # cobros simulados con apagado ordenado (Ctrl+C)
docker compose up -d postgres nats       # PostgreSQL y el bus de eventos (NATS JetStream)
cargo test -p taquilla-saga-tests -- --ignored   # la saga de venta completa (con DATABASE_URL y NATS_URL)
docker compose up -d --build            # todo: los 6 servicios, Prometheus (:9090) y Jaeger (:16686)
cargo test --workspace                   # tests unitarios, de integración y doctests
cargo bench -p taquilla-domain --bench domain   # micro-benchmarks (criterion)
cargo fmt --all --check                  # formato
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p course-site -- sync         # actualiza los enlaces del curso al código
cargo run -p course-site -- build        # genera la web en site-dist/
```

## Estructura

```
Cargo.toml            workspace (versiones, lints y perfiles centralizados)
crates/basics/        fundamentos del lenguaje (capítulo 00): ejemplos pequeños, no lo usa ningún servicio
crates/domain/        tipos y reglas de negocio puras, sin I/O
crates/proto/         contratos Protocol Buffers y código gRPC generado
crates/events/        eventos de dominio, outbox, relay a NATS JetStream y consumidores idempotentes
crates/service/       arranque común: configuración, logs y trazas, métricas, /health, /ready y /metrics
services/catalog/     servicio de catálogo: API REST con Axum sobre PostgreSQL (SQLx)
services/booking/     servicio de reservas (gRPC): tres estrategias sin sobreventa, idempotencia y expiración
services/gateway/     única puerta pública: REST + SSE que traduce a gRPC
services/payments/    servicio de pagos: cobra y reembolsa las reservas de la saga
services/tickets/     emite entradas firmadas (QR con HMAC) y las valida en la puerta, una sola vez
services/notifications/ avisa al comprador de cómo terminó su reserva
tests/saga/           pruebas de punta a punta de la saga: duplicados, desorden, compensación y reinicio
migrations/           esquema SQL versionado (sqlx migrate)
.sqlx/                metadatos de las consultas para compilar sin base de datos
tools/course-site/    genera la web del curso y verifica sus enlaces
docs/curso/           capítulos del curso (español)
docs/plan/            plan de estudio original
openspec/             especificaciones y un cambio por módulo
Dockerfile            imagen de cualquier servicio (cargo-chef + distroless)
deploy/               configuración de Prometheus
deny.toml             política de dependencias (cargo deny)
bench/                carga (oha, opening.py) y la versión Spring Boot del catálogo para comparar
```

## Flujo de trabajo

- **Git Flow**: `master` (producción), `develop` (integración), `feature/mNN-tema` (un módulo del curso por rama), `release/x.y.z`.
- **OpenSpec 2.x**: cada módulo es un cambio en `openspec/changes/` con propuesta, diseño, especificaciones y tareas; al cerrarlo se archiva y sus especificaciones pasan a `openspec/specs/`.
- El código (identificadores y comentarios) está en inglés; las explicaciones, en español.
