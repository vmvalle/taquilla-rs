# Tasks

## 1. Base de datos

- [x] 1.1 `docker-compose.yml`, `.env.example` y migraciones `0001` y `0002`; verificar con `sqlx migrate run`
- [x] 1.2 Dependencia `sqlx`; `MIGRATOR` con `sqlx::migrate!`

## 2. Repositorio

- [x] 2.1 `validate` y `Filter::normalized` en el dominio; verificar con los tests existentes y un doctest
- [x] 2.2 *Trait* `CatalogRepository`, `RepoError` y `MemoryRepository`
- [x] 2.3 `PgRepository`: búsqueda, detalle y publicación transaccional; filas con `TryFrom`
- [x] 2.4 `AppState<R>` y *handlers* genéricos; verificar los 14 tests HTTP con `MemoryRepository`

## 3. Pruebas y CI

- [x] 3.1 10 tests `#[sqlx::test]`, incluidos paridad, *rollback*, *constraint* y fila corrupta
- [x] 3.2 `cargo sqlx prepare`, `SQLX_OFFLINE` y trabajo `database` en CI
- [x] 3.3 `main` con PostgreSQL o memoria; probar con `curl` sobre Docker

## 4. Curso

- [x] 4.1 Capítulo 11 y nota de evolución en el capítulo 10; verificar con `course-site sync --check`
