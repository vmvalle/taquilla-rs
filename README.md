# taquilla-rs

Plataforma de venta de entradas (conciertos, deportes y cine) en Rust: REST con Axum, gRPC con Tonic, arquitectura dirigida por eventos con NATS y Postgres.

Es, ante todo, un **curso práctico de Rust para desarrolladores Java**: cada módulo añade una pieza al sistema y un capítulo que explica los conceptos con enlaces al código exacto.

## Documentación

| Quiero... | Ve a |
|-----------|------|
| **Aprender Rust** siguiendo el curso | [`docs/curso/`](docs/curso/README.md) en Markdown, o la [web interactiva](https://vmvalle.github.io/taquilla-rs/) |
| **Poner el proyecto en marcha** desde cero | [Guía 1 · Puesta en marcha](docs/guia/01-puesta-en-marcha.md) |
| **Arrancar los servicios** y comprar una entrada | [Guía 2 · Servicios](docs/guia/02-servicios.md) |
| **Ejecutar las pruebas** y reproducir el CI | [Guía 3 · Pruebas](docs/guia/03-pruebas.md) |
| **Simular una apertura de venta** con carga | [Guía 4 · Pruebas de carga](docs/guia/04-pruebas-de-carga.md) |
| **Monitorizar** el sistema y medir su rendimiento | [Guía 5 · Monitorización y rendimiento](docs/guia/05-monitorizacion.md) |
| Consultar **puertos, variables, comandos** o resolver un error | [Guía 6 · Referencia rápida](docs/guia/06-referencia.md) |
| Entender la **arquitectura** | [`arquitectura.md`](docs/curso/arquitectura.md): los seis microservicios y cómo se comunican |
| Saber qué es cada **biblioteca** y a qué se parece en Java | [`tecnologias.md`](docs/curso/tecnologias.md) |
| Ver los **resultados de rendimiento** | [Informe de rendimiento](docs/informe-rendimiento.md) y [retrospectiva](docs/retrospectiva.md) |
| Leer las **especificaciones** y el porqué de cada módulo | [`openspec/`](openspec) y el [plan de estudio original](docs/plan/README.md) |
| Ver **qué ha cambiado** | [Changelog](CHANGELOG.md) |

## El sistema

```mermaid
flowchart LR
    client(["Cliente"]) --> catalog["catalog :3000<br/>REST"]
    client --> gateway["gateway :8080<br/>REST + SSE"]
    client --> tickets["tickets :3002<br/>REST"]
    gateway -->|gRPC| booking["booking :50051"]
    catalog -. eventos .-> nats[("NATS JetStream")]
    booking <-. eventos .-> nats
    nats <-. eventos .-> payments["payments"]
    tickets <-. eventos .-> nats
    nats -. eventos .-> notifications["notifications"]
    catalog & booking & payments & tickets & notifications --> pg[("PostgreSQL")]
```

Una compra entra por el `gateway`, `booking` retiene las plazas sin sobrevender, y una saga de eventos cobra (`payments`), emite las entradas firmadas (`tickets`) y avisa al comprador (`notifications`). Si el cobro falla, la saga devuelve las plazas.

## Arranque rápido

Dos caminos. Los detalles, las salidas esperadas y los problemas habituales están en las [guías de operación](docs/guia/README.md).

### A · Solo verlo funcionar (solo necesita Docker)

```bash
git clone https://github.com/vmvalle/taquilla-rs.git && cd taquilla-rs
docker compose up -d --build         # la primera vez compila todo dentro de Docker: tarda bastantes minutos
docker compose ps                    # espera a que los seis servicios estén (healthy)

# Compra dos entradas
curl -s -X POST localhost:8080/bookings -H 'content-type: application/json' \
  -H 'idempotency-key: demo-1' \
  -d '{"session_id": "9c3d2b7a-0000-4000-8000-000000000002", "quantity": 2}'
```

| Qué | Dónde |
|-----|-------|
| Catálogo (REST) | <http://localhost:3000/shows> |
| Reservas (REST + SSE) | `http://localhost:8080/bookings` |
| Entradas | `http://localhost:3002` |
| Prometheus (métricas) | <http://localhost:9090> |
| Jaeger (trazas) | <http://localhost:16686> |
| Monitor de NATS | <http://localhost:8222> |

Sigue en la [guía 2](docs/guia/02-servicios.md#comprar-una-entrada-de-punta-a-punta) para ver la compra completa.

### B · Desarrollar y seguir el curso

Requisitos: [`rustup`](https://rustup.rs) (Rust 1.95 o posterior; el toolchain se instala solo gracias a `rust-toolchain.toml`), `protoc` (`brew install protobuf` o `apt install protobuf-compiler`), Docker y `sqlx-cli`. La [guía 1](docs/guia/01-puesta-en-marcha.md) lo explica paso a paso.

```bash
git clone https://github.com/vmvalle/taquilla-rs.git && cd taquilla-rs
cp .env.example .env                             # configuración local
docker compose up -d postgres nats               # infraestructura
cargo install sqlx-cli --version "~0.9" --no-default-features --features postgres,rustls --locked
sqlx migrate run                                 # esquema (antes de compilar: las consultas se comprueban contra la base)
cargo build --workspace                          # 3-6 minutos la primera vez
cargo test --workspace                           # pruebas rápidas

set -a; source .env; set +a                      # los servicios no leen .env
cargo run -p taquilla-catalog                    # http://localhost:3000/shows
```

### Los comandos de cada día

```bash
cargo run -p taquilla-<servicio>                 # catalog, booking, gateway, payments, tickets, notifications
cargo test --workspace                           # pruebas sin infraestructura
cargo test --workspace -- --ignored              # pruebas con PostgreSQL y NATS, incluida la saga
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
bench/load/opening.sh 3000 2 1000                # apertura de venta: 3.000 compradores, 1.000 plazas
cargo bench -p taquilla-domain --bench domain    # micro-benchmarks
cargo run -p course-site -- sync                 # recalcula los enlaces del curso al código
cargo run -p course-site -- build                # genera la web en site-dist/
```

La lista completa está en la [referencia rápida](docs/guia/06-referencia.md#comandos).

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
docs/guia/            guías de operación: puesta en marcha, servicios, pruebas, carga y monitorización
docs/plan/            plan de estudio original
openspec/             especificaciones y un cambio por módulo
Dockerfile            imagen de cualquier servicio (cargo-chef + distroless)
deploy/               configuración de Prometheus
docker-compose.yml    PostgreSQL, NATS, los seis servicios, Prometheus y Jaeger
deny.toml             política de dependencias (cargo deny)
bench/                carga (opening.sh, opening.py) y la versión Spring Boot del catálogo para comparar
```

## Flujo de trabajo

- **Git Flow**: `master` (producción), `develop` (integración), `feature/mNN-tema` (un módulo del curso por rama), `release/x.y.z`.
- **OpenSpec 2.x**: cada módulo es un cambio en `openspec/changes/` con propuesta, diseño, especificaciones y tareas; al cerrarlo se archiva y sus especificaciones pasan a `openspec/specs/`.
- El código (identificadores y comentarios) está en inglés; las explicaciones, en español.
