# search-query Specification

## Purpose

Convertir el texto que escribe una persona en el buscador en criterios de búsqueda, sin copiar el texto mientras no haga falta.

## Requirements

### Requirement: Sintaxis de consulta
Una consulta SHALL dividirse por espacios; `city:valor` y `kind:valor` SHALL ser filtros, gana el último si se repiten, y cualquier otro fragmento, incluidas claves desconocidas y claves sin valor, MUST tratarse como palabra libre.

#### Scenario: Texto vacío
- **WHEN** la consulta es vacía o solo tiene espacios
- **THEN** no hay palabras ni filtros

#### Scenario: Filtros repetidos
- **WHEN** la consulta es `city:Madrid kind:cinema city:Sevilla`
- **THEN** la ciudad es `Sevilla` y el tipo `cinema`

#### Scenario: Claves desconocidas
- **WHEN** la consulta es `venue:Palau city: 10:30`
- **THEN** las palabras son `venue:Palau`, `city:` y `10:30` y no hay ciudad

### Requirement: Conversión a filtro
Una consulta SHALL convertirse en un filtro con dueño de sus datos, con las palabras unidas por espacios como texto y el tipo validado sin distinguir mayúsculas; un tipo desconocido MUST producir un error.

#### Scenario: Consulta completa
- **WHEN** se convierte `Noche city:madrid kind:Concert`
- **THEN** el filtro tiene tipo concierto, ciudad `madrid` y texto `Noche`

#### Scenario: Tipo desconocido
- **WHEN** se convierte `kind:opera`
- **THEN** la conversión falla indicando el tipo `opera`

#### Scenario: El filtro sobrevive al texto
- **WHEN** el texto de la consulta se libera después de convertirla
- **THEN** el filtro conserva la ciudad
