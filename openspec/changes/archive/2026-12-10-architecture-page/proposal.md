# Proposal

## Why

El curso explica cada servicio en su capítulo, pero no hay una página que muestre el sistema completo: qué componentes hay, cómo se comunican y por qué son microservicios aunque vivan en un único repositorio. Víctor pidió esa página para que la arquitectura quede clara.

## What Changes

- Anexo `docs/curso/arquitectura.md`, publicado en la web como «Arquitectura de Taquilla».
- Responde si Taquilla es un monolito o microservicios y qué se comparte (código de `crates/`) y qué no (procesos, despliegue, tablas).
- Mapa de componentes, tabla de cada servicio (entrada, eventos que publica y consume, tablas), comunicaciones síncronas (REST, gRPC, SSE) y asíncronas (eventos en NATS JetStream), recorrido del *outbox*, la venta de principio a fin, la base de datos compartida y su excepción, observabilidad, puertos y qué cambiaría en producción.
- Enlaces desde el índice del curso y el README.

## Capabilities

### New Capabilities
- Ninguna.

### Modified Capabilities
- `course-site`: el curso incluye un anexo de arquitectura enlazado al código.

## Impact

- Solo documentación. Ningún código cambia.
