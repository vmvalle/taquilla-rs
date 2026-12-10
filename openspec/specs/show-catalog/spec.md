# show-catalog Specification

## Purpose

Consultar el catálogo de espectáculos en memoria: cargarlo desde JSON, buscar con filtros combinables, agrupar y paginar.

## Requirements

### Requirement: Carga desde JSON
El catálogo SHALL cargarse desde una lista JSON de espectáculos y MUST rechazar documentos inválidos, conservando la causa, y espectáculos con identificador repetido.

#### Scenario: Catálogo de ejemplo
- **WHEN** se carga `data/seed.json`
- **THEN** contiene 12 espectáculos, cuatro de cada tipo, en Barcelona, Madrid y Sevilla

#### Scenario: Campo obligatorio ausente
- **WHEN** un espectáculo no tiene `id`
- **THEN** la carga falla con «JSON de catálogo inválido» y la causa menciona el campo `id`

#### Scenario: Identificador repetido
- **WHEN** dos espectáculos comparten identificador
- **THEN** la carga falla indicando ese identificador

### Requirement: Búsqueda combinable
La búsqueda SHALL devolver, en orden de alta, los espectáculos que cumplen todos los criterios presentes: tipo exacto, ciudad exacta sin distinguir mayúsculas y texto contenido en el título sin distinguir mayúsculas. Un criterio ausente o en blanco MUST no filtrar.

#### Scenario: Conciertos en Madrid
- **WHEN** se busca tipo concierto y ciudad `madrid`
- **THEN** el resultado es «Noche de jazz» y «Rock en el Palacio»

#### Scenario: Mayúsculas fuera de ASCII
- **WHEN** se busca el texto `CLÁSICO`
- **THEN** el resultado es «Clásico de balonmano»

#### Scenario: Sin criterios
- **WHEN** el filtro está vacío
- **THEN** el resultado son los 12 espectáculos

### Requirement: Paginación segura
La paginación SHALL devolver la página pedida, empezando en 0, y MUST devolver una página vacía, nunca un error, cuando la página o el tamaño quedan fuera de rango.

#### Scenario: Última página incompleta
- **WHEN** hay 12 resultados y se pide la página 2 de tamaño 5
- **THEN** la página tiene 2 elementos

#### Scenario: Valores extremos
- **WHEN** se pide la página máxima representable con el tamaño máximo representable
- **THEN** la página está vacía

### Requirement: Próximas sesiones
El catálogo SHALL listar las sesiones que empiezan después de un instante dado, de la más próxima a la más lejana, con su espectáculo y hasta un límite.

#### Scenario: Tres próximas sesiones
- **WHEN** se piden 3 sesiones posteriores al 1 de marzo de 2027
- **THEN** son «Maratón popular» (7 de marzo), «Noche de jazz» (14 de marzo) y «Derbi de baloncesto» (21 de marzo)

### Requirement: Catálogo compartido entre hilos
El catálogo SHALL poder compartirse entre hilos, con lecturas simultáneas y escrituras exclusivas; un lector MUST ver siempre el catálogo antes o después de cada alta, nunca a medias.

#### Scenario: Ocho lectores y un escritor
- **WHEN** ocho hilos buscan cines mientras otro publica 50 espectáculos de cine
- **THEN** ningún lector ve disminuir el número de resultados, todos terminan sin errores y el catálogo final tiene 62 espectáculos
