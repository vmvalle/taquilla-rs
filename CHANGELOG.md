# Changelog

Cada módulo del curso es una rama `feature/mNN-*` con su cambio de OpenSpec, mergeada en `develop`. Las etiquetas `mNN` marcan el estado del repositorio al terminar cada módulo.

## 1.0.0 · 10 de diciembre de 2026

Primera versión completa del curso: diecisiete módulos, seis servicios y la web en GitHub Pages.

| Módulo | PR | Qué añade |
|--------|----|-----------|
| m01 · Entorno y Cargo | #1 | Workspace, toolchain, CI, herramienta `course-site` y web del curso |
| m02 · Ownership y préstamos | #2, #5 | Totales sin copias, pago por movimiento, errores provocados que se comprueban como doctests |
| m03 · Structs, enums y *pattern matching* | #3, #5 | Modelo de espectáculos y ciclo de vida de la reserva con *typestate* |
| m04 · Errores | #4, #5 | `thiserror`, `anyhow`, `BookingError` y validaciones |
| m05 · Traits y genéricos | #6 | `Money`, identificadores *newtype*, políticas de precio estáticas y dinámicas |
| m06 · Colecciones y serde | #7 | `Catalog`, búsqueda, `seed.json` |
| m07 · Módulos y tests | #8 | Fachada del dominio, tests de integración, *proptest* |
| m08 · Lifetimes y estado compartido | #9 | `Query<'a>`, `Cow`, `SharedCatalog` |
| m09 · Async con Tokio | #10 | Cola de cobros con apagado ordenado y tiempo virtual |
| m10 · REST con Axum | #11 | Servicio `catalog` |
| m11 · Persistencia con SQLx | #12 | PostgreSQL, migraciones, `query!` comprobado en compilación |
| m12 · Concurrencia y consistencia | #13 | Servicio `booking`: tres estrategias sin sobreventa, idempotencia, expiración |
| m13 · gRPC con Tonic | #14 | `booking` por gRPC con *streaming* y `gateway` REST + SSE |
| m14 · Eventos y bus | #15 | Crate `taquilla-events`: *outbox*, NATS JetStream, consumidores idempotentes, DLQ |
| m15 · Saga | #16 | `payments`, `tickets` (QR firmado con HMAC) y `notifications`; pruebas de la saga |
| m16 · Observabilidad y producción | #17 | Configuración tipada, logs JSON, trazas OTLP, métricas, sondas, Docker, `docker compose`, `cargo deny` |
| m17 · Rendimiento y cierre | #18 | *Benchmarks*, *flamegraph*, prueba de carga, comparación con Spring Boot, informe y retrospectiva |
