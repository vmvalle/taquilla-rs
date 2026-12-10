# Proposal

## Why

El catálogo vive en memoria y se pierde al reiniciar. Pasarlo a PostgreSQL es el caso natural para enseñar SQLx: migraciones, consultas comprobadas al compilar, transacciones, conversión de filas al dominio y tests contra una base real. También obliga a una decisión de diseño propia de Rust: un repositorio asíncrono no admite `dyn`.

## What Changes

- `docker-compose.yml` con PostgreSQL 17 y `.env.example` con `DATABASE_URL`.
- Migraciones `0001_catalog.sql` (`shows`, `sessions` con el *constraint* `sold_within_capacity`) y `0002_booking.sql` (`bookings`, `outbox`), aplicadas al arrancar con `sqlx::migrate!`.
- *Trait* `CatalogRepository` con métodos que devuelven `impl Future + Send`; `MemoryRepository` (catálogo compartido) y `PgRepository` (SQLx).
- `AppState<R>`, *handlers* y `router` genéricos sobre el repositorio.
- `RepoError` y su conversión a `ApiError`.
- Dominio: `validate` extraída de `publish` y `Filter::normalized`, compartidas por ambos almacenamientos.
- `main` usa PostgreSQL si hay `DATABASE_URL` (con semilla si la base está vacía) y memoria si no.
- Tests `#[sqlx::test]` ignorados por defecto; metadatos `.sqlx/` para compilar sin base; trabajo `database` en CI.
- Capítulo 11 del curso y nota de evolución en el capítulo 10.

## Capabilities

### New Capabilities
- `catalog-persistence`: almacenamiento del catálogo en PostgreSQL.

### Modified Capabilities
- `workspace`: el CI comprueba también la capa SQL.

## Impact

- Dependencia del workspace: `sqlx` 0.9 (Postgres, rustls, migraciones, `uuid`, `chrono`, `json`).
- Herramienta de desarrollo: `sqlx-cli`.
