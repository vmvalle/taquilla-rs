# Design

## Context

El servicio `catalog` (módulo 10) sirve un `Arc<RwLock<Catalog>>`. El módulo 12 necesitará vender plazas de forma concurrente entre réplicas, y eso solo se puede garantizar en la base de datos.

## Goals / Non-Goals

**Goals:**
- Las mismas búsquedas con el mismo resultado en memoria y en PostgreSQL.
- SQL visible y comprobado al compilar; el CI compila sin base.
- `cargo test` funciona sin Docker.

**Non-Goals:**
- Reservas y venta concurrente (módulo 12); la tabla `bookings` solo se crea.
- Publicar eventos (módulo 14); la tabla `outbox` solo se crea.

## Decisions

- **Genéricos, no `dyn`.** Un *trait* con métodos asíncronos no es *dyn-compatible*. `AppState<R>` monomorfiza los *handlers*; la alternativa `async-trait` reservaría memoria en cada llamada.
- **`impl Future + Send` en el *trait*.** Axum exige futuros `Send`; `async fn` en la declaración no lo garantiza. Las implementaciones siguen usando `async fn`.
- **`MemoryRepository` con `std::future::ready`.** No espera nada; evita una máquina de estados vacía (Clippy `unused_async_trait_impl`).
- **`Capacity` como `jsonb` más una columna `capacity`.** El *enum* se lee siempre entero; el total en columna permite el *constraint*. Al leer se comprueba que coinciden (`RepoError::CorruptRow`).
- **Claves de búsqueda calculadas en Rust** (`title_key`, `city_key`) con `to_lowercase`, como el catálogo en memoria, para no depender de la *collation* de la base.
- **Sin N+1.** Página y total en paralelo (`try_join!`), sesiones de toda la página con `= any($1)`.
- **`publish` transaccional** con `on conflict do nothing` para el id repetido y `unnest` para insertar todas las sesiones en una sentencia.
- **Tests de base ignorados por defecto** y lanzados en CI con `-- --ignored`, en un trabajo con PostgreSQL como servicio.

## Risks / Trade-offs

- [`.sqlx/` desactualizado] → `cargo sqlx prepare --check` en CI.
- [Dos copias de los *handlers*, una por repositorio] → coste de compilación pequeño; llamadas estáticas en ejecución.
