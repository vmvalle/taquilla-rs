# Tasks

## 1. Crate común

- [x] 1.1 `config`: `from_env`, `from_iter`, `Secret` y `ConfigError`
- [x] 1.2 `telemetry`: filtro, texto o JSON, OTLP opcional y cierre ordenado
- [x] 1.3 `prometheus`: registro, mantenimiento y middleware `track`
- [x] 1.4 `admin` y `probe`: `/health`, `/ready`, `/metrics` y `--health`

## 2. Servicios

- [x] 2.1 Los seis `main` con `Config`, telemetría, métricas y sondas
- [x] 2.2 *Span* por mensaje en los consumidores y métricas de eventos y *outbox*
- [x] 2.3 Métricas e `#[instrument]` en `booking` y `tickets`

## 3. Producción

- [x] 3.1 `Dockerfile` con `cargo-chef` y `distroless`
- [x] 3.2 `docker-compose.yml` completo con Prometheus y Jaeger
- [x] 3.3 `cargo deny` y construcción de imágenes en el CI
- [x] 3.4 Prueba manual: el `correlation_id` de una compra en los cinco servicios

## 4. Curso

- [x] 4.1 Capítulo 16, glosario y notas de evolución
