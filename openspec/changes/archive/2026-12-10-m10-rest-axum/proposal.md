# Proposal

## Why

El catálogo ya sabe buscar, paginar y compartirse entre hilos, pero nadie puede usarlo desde fuera. Exponerlo por HTTP es el caso natural para enseñar Axum, extractores, estado compartido, errores como respuestas, *middleware* de Tower y tests sin red.

## What Changes

- `services/catalog` pasa de imprimir la versión a servir una API REST: `GET /health`, `GET /shows`, `POST /shows`, `GET /shows/{id}` y `GET /shows/{id}/sessions`. La versión se imprime con `--version`.
- DTO (`ShowDto`, `SessionDto`, `Page`, `SearchParams`, `NewShowDto`) separados del dominio; validación de sesiones futuras y aforo no vacío.
- `ApiError` con `IntoResponse` y respuestas JSON uniformes (400, 404, 422, 500).
- Capas: traza por petición, *timeout* de 5 s e identificador `x-correlation-id` generado o propagado.
- Apagado ordenado con Ctrl+C y `SIGTERM`.
- `Clock` se mueve de `payments` al dominio; `SystemClock` queda tras la *feature* `system-clock`.
- `catalog.http` con peticiones de ejemplo.
- Capítulo 10 del curso y notas de evolución en los capítulos 01 y 09.

## Capabilities

### New Capabilities
- `catalog-api`: API HTTP del catálogo.

### Modified Capabilities
- Ninguna.

## Impact

- Dependencias del workspace: `axum`, `tower`, `tower-http`. `uuid` con `v4` solo en el catálogo.
