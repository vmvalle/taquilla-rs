# Tasks

## 1. Modelo y JSON

- [x] 1.1 Ids en `Show` y `Session`, `Money` en `Zone`; adaptar `ShowRepository` y `publish`; verificar los tests del repositorio
- [x] 1.2 Derivar `Serialize`/`Deserialize` con los atributos de forma; verificar `json_shapes` y el documento antiguo
- [x] 1.3 `data/seed.json` con 12 espectáculos; verificar que carga en los tests

## 2. Catálogo

- [x] 2.1 `Catalog` con índice y claves precalculadas; verificar búsqueda por id y duplicados
- [x] 2.2 `search`, `by_kind`, `cities`, `total_places`, `upcoming` y `page`; verificar el test de tabla y las páginas fuera de rango
- [x] 2.3 Ejemplo `search_catalog`; verificar la salida con filtros y con un tipo inválido

## 3. Curso

- [x] 3.1 `course-site` entiende cadenas *raw* y atributos de varias líneas; verificar con tests propios
- [x] 3.2 Capítulo 06 y notas de evolución; verificar con `course-site sync --check`
