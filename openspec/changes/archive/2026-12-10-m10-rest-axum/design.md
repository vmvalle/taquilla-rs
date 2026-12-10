# Design

## Context

`Catalog` y `SharedCatalog` existen en el dominio (módulos 06 y 08); `Query` interpreta la sintaxis de búsqueda. El binario del catálogo solo imprimía la versión.

## Goals / Non-Goals

**Goals:**
- Un único formato de error JSON para todos los fallos, incluidos los de los extractores.
- Ningún detalle interno en las respuestas 500.
- Tests de toda la API sin abrir puertos.

**Non-Goals:**
- Persistencia (módulo 11), autenticación, OpenAPI.

## Decisions

- **Extractores envueltos en `Result`**: el *handler* recibe el rechazo y lo convierte en `ApiError`; sin ello Axum respondería en texto plano.
- **400 frente a 422**: JSON ilegible o *query string* inválida es 400; JSON legible que no encaja con el tipo o incumple una regla es 422, como hace Axum por defecto.
- **`std::sync::RwLock`** en lugar del de Tokio que proponía el plan: ningún *handler* espera con el cerrojo tomado.
- **`into_show(now)` en lugar de `TryFrom`**: la validación necesita la hora actual.
- **`Clock` en el dominio con `SystemClock` tras una *feature***: dos servicios lo necesitan y el dominio sigue sin poder leer el reloj por sí solo.
- **`q` con la sintaxis del módulo 08** y `kind`/`city` como parámetros que la sobrescriben.
- **Respuesta paginada con `total`** en lugar de una lista suelta.

## Risks / Trade-offs

- [Datos en memoria: se pierden al reiniciar] → Postgres en el módulo 11, sin cambiar los *handlers*.
