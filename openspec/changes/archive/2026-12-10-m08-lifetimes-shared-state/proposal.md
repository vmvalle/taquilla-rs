# Proposal

## Why

El buscador recibirá consultas escritas por personas (`noche city:Madrid kind:concert`) y el servicio de catálogo atenderá muchas peticiones a la vez. Son los dos casos naturales para enseñar *lifetimes* (un parser que no copia) y estado compartido entre hilos (`Arc` + `RwLock`), antes de entrar en `async`.

## What Changes

- Módulo `query` con `Query<'a>`, `Query::parse` sin copias, `Query::text` con `Cow` y `TryFrom<Query> for Filter` con `QueryError`.
- `ShowKind` implementa `FromStr` (sin distinguir mayúsculas), con `ALL`, `as_str` y el error `UnknownKind`.
- `SharedCatalog = Arc<RwLock<Catalog>>` y `Catalog::into_shared`.
- Test de integración con ocho lectores y un escritor, y otro con `thread::scope`.
- Ejemplo `lock_contention` que compara `Mutex` y `RwLock`.
- Anexo `errores-lifetimes.md` con seis errores de compilación y un `panic` de `RefCell`, verificados como doctests.
- Capítulo 08 del curso.

## Capabilities

### New Capabilities
- `search-query`: interpretación de consultas de búsqueda escritas por personas.

### Modified Capabilities
- `show-catalog`: el catálogo se puede compartir entre hilos.

## Impact

- Ninguna dependencia nueva.
