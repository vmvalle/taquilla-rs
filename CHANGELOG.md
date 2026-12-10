# Changelog

Cada módulo del curso es una rama `feature/mNN-*` con su cambio de OpenSpec, mergeada en `develop`. Las etiquetas `mNN` marcan el estado del repositorio al terminar cada módulo.

## 1.5.0 · 10 de diciembre de 2026

| Cambio | PR | Qué cambia |
|--------|----|-----------|
| Guías de operación | #33 | Carpeta `docs/guia` con seis guías comprobadas comando a comando: puesta en marcha desde cero, arrancar los servicios, ejecutar las pruebas, pruebas de carga (apertura de venta con la saga completa), monitorización y rendimiento (logs, Prometheus, Jaeger, NATS, PostgreSQL, *flamegraphs*) y referencia rápida. El README pasa a ser un mapa. La web publica las guías en un grupo propio y `opening.py` acepta `--session` |

## 1.4.0 · 10 de diciembre de 2026

| Cambio | PR | Qué cambia |
|--------|----|-----------|
| Revisión de rendimiento | #30 | El listado del catálogo devuelve resúmenes calculados por la base (`ShowSummary`): de 2.360 a 4.240 peticiones/s. `payments` cobra hasta 8 reservas a la vez (`Handler::concurrency`, `PAYMENTS_CONCURRENCY`): 200 cobros en 6,5 s en lugar de 47 s. El *outbox* serializa sin `serde_json::Value`. Informe de rendimiento, retrospectiva y capítulos 11, 14, 15 y 17 actualizados |

## 1.3.0 · 10 de diciembre de 2026

| Cambio | PR | Qué cambia |
|--------|----|-----------|
| Curso desde cero | #27 | Cada capítulo presenta sus conceptos y tecnologías antes de usarlos: una sección de conceptos previos con diagramas y tabla de vocabulario (Tokio, Axum, SQLx, gRPC, NATS JetStream, saga, observabilidad...), 41 diagramas nuevos y el anexo «Mapa de tecnologías» con el equivalente en Java de cada biblioteca. Solo documentación |

## 1.2.0 · 10 de diciembre de 2026

| Cambio | PR | Qué cambia |
|--------|----|-----------|
| Inventario propio de booking | #24 | `booking` deja de escribir en `sessions.sold` del catálogo: guarda el aforo vendido en su tabla `inventory`, alimentada por `ShowPublished`, que ahora lleva las sesiones (transferencia de estado en el evento). Migración `0006` con copia de las ventas; `durable_consumer` crea o actualiza el consumidor para adoptar temas nuevos. Capítulos 11 a 15, glosario y página de arquitectura actualizados |

## 1.1.0 · 10 de diciembre de 2026

| Cambio | PR | Qué añade |
|--------|----|-----------|
| m00 · Fundamentos del lenguaje | #21 | Capítulo 00 antes del 01: variables, tipos, funciones, control de flujo, texto, `struct` + `impl`, enums, `Option`, `Result` y traits, con el crate de práctica `taquilla-basics` y sus ejemplos comprobados en `cargo test` |
| Anexo de arquitectura | #21 | Página que explica los seis microservicios, qué comparten en el monorepo y cómo se comunican: REST, gRPC, SSE, eventos en NATS JetStream, *outbox* y saga |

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
