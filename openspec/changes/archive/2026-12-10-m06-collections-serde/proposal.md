# Proposal

## Why

El servicio `catalog` (módulo 10) necesita buscar, filtrar y paginar espectáculos y hablar JSON. Si el catálogo vive en el dominio, probado sin servidor, el módulo 10 solo tendrá que añadir el enrutado. Es el momento de enseñar colecciones, iteradores perezosos, closures y `serde`.

## What Changes

- `Show` gana `id`, `description` opcional y `sessions`; `Session` gana `id`; `Zone` usa `Money`. **BREAKING** para `ShowRepository::insert` y `publish`, que ya no reciben el id aparte.
- `Serialize`/`Deserialize` en los tipos del catálogo, con la forma del JSON fijada por tests (`rename_all`, `transparent`, `from`/`into`, etiquetado adyacente, `default`).
- `Catalog` con índice por id, claves de búsqueda precalculadas, `search` perezosa, `by_kind`, `cities`, `total_places`, `upcoming` y la función `page`.
- `data/seed.json` con 12 espectáculos y ejemplo `search_catalog`.
- `course-site`: el cálculo de rangos entiende cadenas *raw* de varias líneas y atributos partidos en varias líneas.
- Capítulo 06 del curso y notas de evolución en los capítulos 03 y 05.

## Capabilities

### New Capabilities
- `show-catalog`: carga, búsqueda, agrupación y paginación del catálogo en memoria.

### Modified Capabilities
- `show-catalog-model`: formato JSON de espectáculos, sesiones y aforos.

## Impact

- Dependencias: `serde` (con `derive`) y `serde_json` pasan a ser dependencias normales de `taquilla-domain`; features `serde` en `chrono` y `uuid`.
