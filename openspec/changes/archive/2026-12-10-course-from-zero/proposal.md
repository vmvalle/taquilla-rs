# Proposal

## Why

Víctor revisó el curso y vio que no estaba redactado para alguien que aprende Rust desde cero, aunque sepa Java: los capítulos entraban directamente en el código del proyecto y usaban conceptos (pila y montón, *lifetimes*, futures, extractores) y tecnologías (Tokio, Axum, SQLx, gRPC, NATS JetStream, Prometheus, Docker) sin presentarlos antes. Diecisiete de los dieciocho capítulos tenían como mucho un diagrama.

## What Changes

- Cada capítulo gana, después del «Puente desde Java», una sección de conceptos previos: qué es la tecnología o la idea, qué problema resuelve, cómo encaja con lo anterior, un diagrama del modelo mental y una tabla de vocabulario.
- Diagramas Mermaid y tablas nuevos dentro de las explicaciones donde había un proceso descrito solo con texto: el operador `?`, despacho estático y dinámico, iteradores perezosos, el runtime de Tokio, el viaje de una petición en Axum, los dos momentos de SQLx, el esquema de tablas, la sobreventa, la generación de código gRPC, JetStream, el consumidor idempotente, los reintentos y la DLQ, la saga, HMAC, los pilares de la observabilidad y la imagen multietapa.
- El capítulo 00 explica el modelo de compilación frente a la JVM y la sintaxis que los capítulos siguientes usan antes de explicarla (genéricos, *turbofish*, *closures*, rutas, atributos).
- Anexo nuevo `docs/curso/tecnologias.md`: qué es cada biblioteca y herramienta, para qué la usa Taquilla, su equivalente en Java y el capítulo que la introduce, más un índice de conceptos de Rust por capítulo.
- El índice del curso muestra el recorrido por fases y dice qué se da por sabido.

## Capabilities

### New Capabilities
- Ninguna.

### Modified Capabilities
- `course-site`: cada capítulo presenta sus conceptos y tecnologías antes de usarlos, y el curso incluye un mapa de tecnologías.

## Impact

- Solo documentación. Ningún código cambia. Markdown y web siguen sincronizados porque la web se genera del Markdown.
