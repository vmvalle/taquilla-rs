# Design

## Decisiones

- **Un crate compartido, no un framework.** `taquilla-service` ofrece funciones pequeñas (`telemetry::init`, `prometheus::install`, `admin::routes`); cada `main` las llama en orden y se lee de arriba abajo, sin anotaciones mágicas.
- **Capas opcionales.** El subscriber de `tracing` se compone con `Option<Layer>`: JSON o texto, OTLP o nada, sin `Box<dyn Layer>`.
- **El `correlation_id` es la clave de búsqueda.** Viaja por HTTP, gRPC y el sobre del evento, y cada frontera lo pone en un *span*. Las trazas OTLP de cada servicio son independientes (no se propaga `traceparent`); en Jaeger se buscan por la etiqueta `correlation_id`.
- **Etiquetas de cardinalidad fija.** Las métricas usan la plantilla de ruta (`MatchedPath`) y resultados enumerados; nunca un id.
- **`/ready` comprueba de verdad.** `select 1` con un segundo de límite y el estado de la conexión de NATS; 503 con la lista de problemas.
- **Sonda dentro del binario.** La imagen `distroless` no tiene shell ni `curl`, así que el propio binario hace la comprobación (`service --health`). `booking` usa el protocolo de salud de gRPC.
- **Una imagen, seis binarios.** El `builder` compila los seis a la vez y es idéntico para todos; solo la etapa final depende de `SERVICE`.
- **Debian 13.** `cargo-chef` sobre `rust:1.100.1-trixie` y `distroless/cc-debian13:nonroot`: el mismo glibc en la compilación y en la ejecución.
