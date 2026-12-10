# Tasks

## 1. Base

- [x] 1.1 Mover `Clock` al dominio con la *feature* `system-clock`; verificar los tests de `payments`
- [x] 1.2 Dependencias `axum`, `tower` y `tower-http`; `AppState` con catálogo compartido y reloj

## 2. API

- [x] 2.1 DTO, `SearchParams::filter` y `NewShowDto::into_show`; verificar validaciones
- [x] 2.2 `ApiError` con `IntoResponse` y conversiones `From`; verificar códigos 400, 404 y 422
- [x] 2.3 Rutas y *handlers*; verificar con 14 tests `oneshot`
- [x] 2.4 Capas de traza, *timeout* y `x-correlation-id`; verificar cabecera generada y propagada

## 3. Binario y curso

- [x] 3.1 `main` con configuración por entorno y apagado con Ctrl+C o `SIGTERM`; probar con `curl`
- [x] 3.2 `catalog.http`, capítulo 10 y notas de evolución; verificar con `course-site sync --check`
