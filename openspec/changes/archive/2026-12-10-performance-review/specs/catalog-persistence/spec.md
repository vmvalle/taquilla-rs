# Spec Delta

## MODIFIED Requirements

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
