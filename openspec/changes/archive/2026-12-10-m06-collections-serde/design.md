# Design

## Context

Tras el módulo 05 hay identificadores, dinero y un repositorio en memoria, pero `Show` no tiene id ni sesiones y nada se serializa.

## Goals / Non-Goals

**Goals:**
- Buscar sin asignar memoria por espectáculo visitado.
- Un JSON legible y estable, fijado por tests.
- Que el formato admita campos nuevos sin romper ficheros antiguos.

**Non-Goals:**
- Búsqueda de texto completo, acentos insensibles (`clasico` no encuentra `Clásico`) o índices invertidos.
- Concurrencia: el catálogo compartido llega en el módulo 08.

## Decisions

- **`Vec<Show>` + `HashMap<ShowId, usize>`** en lugar de solo `HashMap<ShowId, Show>`: conserva el orden de alta (resultados deterministas) y los recorridos son secuenciales en memoria.
- **Claves en minúsculas precalculadas** (`Vec<SearchKey>` paralelo): `to_lowercase` una vez por espectáculo al insertar y una vez por criterio al buscar. Comparar con `eq_ignore_ascii_case` fallaría con `Á`.
- **`search` devuelve `impl Iterator + use<'_>`**: quien llama decide si cuenta, pagina o recoge, y el iterador no depende de la vida del filtro.
- **Etiquetado adyacente para `Capacity`** (`type` + `layout`) en vez del interno que proponía el plan: el interno no admite la variante `Zones(Vec<Zone>)`, que es una lista.
- **`Seat` como `[fila, número]`** con `from`/`into`: un tercio del tamaño en salas con cientos de butacas.
- **Sin `deny_unknown_fields`**: servicios desplegados por separado deben tolerar campos nuevos.
- **`Show` con id propio**: la API REST y los eventos necesitan identificar el espectáculo; el repositorio deja de recibir el id aparte.

## Risks / Trade-offs

- [Dos vectores paralelos pueden desincronizarse] → Solo `insert` los modifica, y `find` usa `get` en lugar de indexar.
- [Cambio de firma de `publish`] → Se actualiza el capítulo 05 con una nota de evolución.
