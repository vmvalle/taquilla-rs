# 16 · Observabilidad y producción

**Fase E · Producción** · Tiempo estimado: 8-10 h · Dificultad para un dev Java: ★★☆

## Objetivo

Hacer que Taquilla sea operable: logs estructurados y trazas con `tracing`, propagación del `correlation_id` de extremo a extremo, métricas, configuración, imágenes Docker pequeñas y una canalización de CI que bloquee la deuda.

## Conexión con Taquilla

Con seis servicios y un bus, «no funciona» deja de ser un diagnóstico. Necesitas seguir una petición desde el `POST /reservas` hasta el `EntradaEmitida` y saber qué hizo cada servicio y cuánto tardó. También necesitas poder arrancarlo todo con un solo comando.

## Lectura mínima

1. Documentación de [`tracing`](https://docs.rs/tracing) y `tracing-subscriber`: *spans*, eventos, `#[instrument]`, formato JSON y filtros por entorno.
2. [OpenTelemetry para Rust](https://opentelemetry.io/docs/languages/rust/) y el crate `tracing-opentelemetry`.
3. Crates `metrics` y un exportador Prometheus (o el que prefieras), más `tower-http` para capas de traza.
4. [cargo-chef](https://github.com/LukeMathWalker/cargo-chef) para builds de Docker con caché de dependencias.
5. Effective Rust, ítems 29 y 32 (Clippy y CI). Si tienes *Zero To Production*, los capítulos de observabilidad y despliegue.

## Puente desde Java

| Java | Rust |
|------|------|
| SLF4J + Logback | `tracing` + `tracing-subscriber` |
| MDC | Campos de un *span*, heredados por todo lo que ocurre dentro |
| Micrometer | Crate `metrics` + exportador |
| OpenTelemetry Java Agent (instrumentación automática) | Instrumentación **explícita** con `tracing` y exportación OTLP |
| Spring Boot Actuator | Rutas `/health` y `/ready` y `/metrics` propias |
| `application.yml` + perfiles | Variables de entorno y un `struct` de configuración (`config`, `figment`) |
| Imagen con JRE (~200 MB o más) | Binario nativo en imagen mínima |
| Dependabot, OWASP dependency-check | Dependabot, `cargo audit`, `cargo deny` |

## Concepto → Taquilla

**Logs estructurados con contexto.** Inicializa `tracing` una vez, con salida JSON en producción:

```rust
use tracing_subscriber::{fmt, EnvFilter, prelude::*};

pub fn iniciar_trazas() {
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with(fmt::layer().json())
        .init();
}
```

Un *span* por unidad de trabajo, con los campos de negocio que quieras ver en todos los logs de dentro:

```rust
#[tracing::instrument(skip(pool), fields(reserva_id = %id, correlation_id = %correlacion))]
pub async fn procesar(pool: &PgPool, id: Uuid, correlacion: Uuid) -> anyhow::Result<()> {
    tracing::info!("iniciando cobro");
    // ... todo lo que se registre aquí hereda reserva_id y correlation_id
    Ok(())
}
```

**Propagación del `correlation_id`** (el requisito de trazabilidad del [caso práctico](00-caso-practico.md)):

| Frontera | Cómo viaja |
|----------|-----------|
| Cliente → `gateway` (HTTP) | Cabecera `x-correlation-id`; se genera si falta |
| `gateway` → `booking` (gRPC) | *Metadata* `x-correlation-id` |
| `booking` → bus | Campo `correlation_id` del `Sobre<T>` (módulo 14) |
| Consumidor | Se restaura en el *span* al procesar cada mensaje |

Para trazas distribuidas completas, exporta los *spans* a un colector OpenTelemetry (por ejemplo Jaeger o Tempo en `docker compose`) con `tracing-opentelemetry` y el exportador OTLP. Ajusta nombres de crates y versiones a la documentación vigente.

**Métricas mínimas** por servicio: peticiones por ruta y código, latencia (histograma), reservas creadas, reservas rechazadas por aforo, mensajes procesados, mensajes en cartas muertas, y tamaño de la cola del *outbox* (la métrica más útil para detectar un relay atascado).

**Salud:** `/health` (vivo) y `/ready` (puede atender: base de datos y bus accesibles).

**Configuración** por entorno, validada al arrancar. Falla rápido si falta algo:

```rust
#[derive(Debug, serde::Deserialize)]
pub struct Config {
    pub database_url: String,
    pub nats_url: String,
    pub puerto: u16,
    pub clave_firma_entradas: String,
}

pub fn cargar() -> anyhow::Result<Config> {
    Ok(envy::from_env::<Config>()?) // o config / figment
}
```

**Imagen Docker** de varias etapas con caché de dependencias (`cargo-chef`):

```dockerfile
FROM rust:1-bookworm AS chef
RUN cargo install cargo-chef
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
RUN apt-get update && apt-get install -y protobuf-compiler
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
COPY . .
ENV SQLX_OFFLINE=true
RUN cargo build --release -p taquilla-booking

FROM gcr.io/distroless/cc-debian12 AS runtime
COPY --from=builder /app/target/release/taquilla-booking /usr/local/bin/booking
ENTRYPOINT ["/usr/local/bin/booking"]
```

**CI ampliado:** formato, Clippy, tests, `cargo audit` o `cargo deny` (vulnerabilidades y licencias), comprobación de metadatos de SQLx (`cargo sqlx prepare --check`) y construcción de imágenes.

## Entregable

1. Crate o módulo compartido `taquilla-observabilidad` con `iniciar_trazas`, extracción y propagación del `correlation_id` (HTTP, gRPC y eventos) y utilidades de métricas.
2. Todos los servicios con `#[instrument]` en los puntos de entrada, logs JSON y `/health`, `/ready`, `/metrics`.
3. `docker-compose.yml` completo: Postgres, NATS, los seis servicios, Prometheus y un colector/visor de trazas. `docker compose up` debe dejarlo todo funcionando.
4. Un `Dockerfile` por servicio (o uno parametrizado) con `cargo-chef` y tamaño final anotado.
5. Prueba manual documentada: una reserva completa cuyo `correlation_id` se encuentra en los logs de los cinco servicios que interviene.
6. CI ampliado, con el fallo deliberado de un lint o de una dependencia vulnerable para confirmar que bloquea.
7. `git tag m16`.

## Autoevaluación

- [ ] Sabes explicar qué es un *span* y en qué se diferencia de un evento de log.
- [ ] Puedes responder con las métricas del sistema a: «¿cuánto tarda reservar y qué porcentaje falla por aforo?».
- [ ] La aplicación falla al arrancar con un mensaje claro si falta una variable de configuración.
- [ ] Ningún secreto ni dato personal aparece en logs o imágenes.
- [ ] Sabes por qué una imagen de varias etapas es más pequeña y más segura.

## Trampas habituales

- Logs en texto libre que hay que «parsear con grep»: usa campos estructurados.
- Métricas con etiquetas de cardinalidad ilimitada (por ejemplo, un `reserva_id` como etiqueta).
- Compilar sin `SQLX_OFFLINE` o sin `protoc` dentro de Docker.
- Un `/ready` que siempre devuelve 200.

---

Anterior: [15 · Saga y servicios consumidores](15-saga-servicios.md) · [Índice](README.md) · Siguiente: [17 · Rendimiento y cierre](17-rendimiento-cierre.md)
