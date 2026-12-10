# catalog-persistence Specification

## Purpose

Guardar el catálogo en PostgreSQL con el mismo comportamiento que el catálogo en memoria.

## Requirements

### Requirement: Esquema versionado
El esquema SHALL definirse con migraciones SQL numeradas en `migrations/` que el servicio MUST aplicar al arrancar; la tabla `sessions` MUST describir solo lo publicado (fecha, distribución, aforo y precio) y MUST NOT guardar plazas vendidas, que son de booking.

#### Scenario: Sesiones sin ventas
- **WHEN** se aplican todas las migraciones
- **THEN** `sessions` no tiene las columnas `sold` ni `version`, e `inventory` conserva las ventas que hubiera

#### Scenario: Sobreventa en la base
- **WHEN** una sentencia intenta fijar `sold = capacity + 1` en una sesión
- **THEN** la columna no existe en `sessions`; el *constraint* equivalente es `inventory_sold_within_capacity`, en la tabla de booking

### Requirement: Publicación atómica
`PgRepository::publish` SHALL validar el espectáculo con las reglas del dominio y guardar el espectáculo y todas sus sesiones en una transacción; un id repetido MUST dar `PublishError::AlreadyExists`.

#### Scenario: Espectáculo con sesiones
- **WHEN** se publica un espectáculo con una sesión por zonas y otra con butacas
- **THEN** `find` lo devuelve igual, con las sesiones ordenadas por fecha

#### Scenario: Fallo a mitad
- **WHEN** la inserción de las sesiones falla
- **THEN** el espectáculo tampoco queda guardado

#### Scenario: Título en blanco
- **WHEN** se publica un espectáculo con título en blanco
- **THEN** el error es `PublishError::EmptyTitle`

### Requirement: Búsqueda equivalente a la memoria
`PgRepository::search` SHALL devolver, para cualquier filtro y página, los mismos resúmenes de espectáculo (sus campos, el número de sesiones y el inicio de la primera), en el mismo orden y con el mismo total que `MemoryRepository`, y MUST NOT leer el aforo de las sesiones para ello.

#### Scenario: Ciudad sin distinguir mayúsculas
- **WHEN** se busca la ciudad `" MADRID "` sobre la semilla
- **THEN** hay 5 resultados, todos en Madrid y con al menos una sesión

#### Scenario: Paridad
- **WHEN** se comparan ambos repositorios con varios filtros y páginas, incluida una fuera de rango
- **THEN** los resultados son idénticos

#### Scenario: Detalle inexistente
- **WHEN** se busca un id que no existe
- **THEN** el resultado es `None`

### Requirement: Filas validadas
Las filas leídas SHALL convertirse al dominio con `TryFrom`; un tipo desconocido o una capacidad que no coincide con su distribución MUST dar `RepoError::CorruptRow`.

#### Scenario: Capacidad incoherente
- **WHEN** la columna `capacity` de una sesión no coincide con el total de `layout`
- **THEN** `find` devuelve `RepoError::CorruptRow`

### Requirement: Almacenamiento intercambiable
La API HTTP SHALL funcionar igual sobre cualquier `CatalogRepository`; el servicio MUST usar PostgreSQL si existe `DATABASE_URL` y memoria en caso contrario.

#### Scenario: API sobre PostgreSQL
- **WHEN** se pide `/shows?city=sevilla&size=2` con `PgRepository`
- **THEN** la respuesta es 200 con 2 elementos y `total` 3
