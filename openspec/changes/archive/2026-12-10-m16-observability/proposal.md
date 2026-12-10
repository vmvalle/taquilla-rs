# Proposal

## Why

Con seis servicios y un bus, «no funciona» deja de ser un diagnóstico. Hace falta seguir una compra de principio a fin, medir cuánto tarda y cuánto falla cada paso, saber si un servicio puede atender, y arrancarlo todo con un solo comando en imágenes pequeñas.

## What Changes

- `taquilla-service` gana la configuración tipada (`config::from_env`, `Secret`), los logs y trazas (`telemetry::init`: texto o JSON, exportación OTLP opcional), las métricas (`prometheus::install`, middleware `track`), las rutas de administración (`admin`: `/health`, `/ready`, `/metrics`) y la sonda `--health` (`probe`).
- Los seis servicios cargan su configuración en un `struct` y fallan al arrancar si falta algo; los secretos no se imprimen.
- Cada consumidor procesa cada mensaje dentro de un *span* con el `correlation_id` del sobre; `booking` instrumenta `reserve`.
- Métricas de negocio: reservas por resultado, latencia de reserva, eventos por resultado, *outbox* pendiente y publicado, lecturas de la puerta.
- `Dockerfile` parametrizado con `cargo-chef` y `distroless`; `docker-compose.yml` con los seis servicios, Prometheus y Jaeger.
- CI: `cargo deny` (vulnerabilidades, licencias, orígenes) y construcción de las imágenes.
- `bus::connect_from_env` se sustituye por `bus::connect_optional`; `init_tracing` por `telemetry::init`.

## Capabilities

### New Capabilities
- `observability`: logs, trazas, métricas y sondas de los servicios.
- `deployment`: imagen, entorno completo y controles del CI.

### Modified Capabilities
- Ninguna.

## Impact

- Dependencias: `metrics`, `metrics-exporter-prometheus`, `opentelemetry`, `opentelemetry_sdk`, `opentelemetry-otlp`, `tracing-opentelemetry` y `envy`.
- Configuración: `LOG_FORMAT`, `OTEL_EXPORTER_OTLP_ENDPOINT`, `ADMIN_ADDR` (booking, payments, notifications).
- Todas las crates son `publish = false`.
