# Proposal

## Why

El motivo para aprender Rust era el rendimiento. Hay que medirlo en lugar de suponerlo: qué piezas son rápidas, dónde está el cuello de botella de verdad, cuánto valen los ajustes de compilación y qué diferencia hay con una implementación equivalente en Java. Y cerrar el curso con una retrospectiva.

## What Changes

- *Benchmarks* con `criterion` del dominio: consulta, búsqueda (1.000 y 10.000 espectáculos), subcadenas A/B y precios.
- `Catalog::search` busca el texto con `memchr::memmem::Finder` (casi 2x).
- Perfil `profiling` y ejemplo `catalog/examples/profile.rs` (muestreo con `pprof`, pilas *folded* para `inferno`).
- Los *pools* de PostgreSQL desactivan `test_before_acquire` (+17 % en el listado).
- `bench/`: datos de prueba, prueba de apertura de venta («aceptadas = aforo») y el catálogo en Spring Boot para comparar.
- `docs/informe-rendimiento.md`, `docs/retrospectiva.md` y capítulo 17.

## Capabilities

### New Capabilities
- `performance`: medidas reproducibles y garantías bajo carga.

### Modified Capabilities
- Ninguna.

## Impact

- Dependencias: `memchr` (dominio); `criterion` y `pprof` solo de desarrollo.
- Sin cambios de API ni de esquema.
