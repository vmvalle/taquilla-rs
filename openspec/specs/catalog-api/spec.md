# catalog-api Specification

## Purpose

Publicar y consultar el catálogo de espectáculos por HTTP con respuestas JSON coherentes.

## Requirements

### Requirement: Búsqueda paginada
`GET /shows` SHALL devolver una página de resultados con `items`, `page`, `size` y `total`, filtrando por `q` (sintaxis de consulta), `kind` y `city`; `kind` y `city` MUST prevalecer sobre lo que diga `q`. El tamaño de página SHALL limitarse a 1..100, 20 por defecto.

#### Scenario: Catálogo vacío
- **WHEN** se pide `/shows` sobre un catálogo vacío
- **THEN** la respuesta es 200 con `items` vacío y `total` 0

#### Scenario: Filtro por ciudad y tipo
- **WHEN** se pide `/shows?city=madrid&kind=concert`
- **THEN** los resultados son «Noche de jazz» y «Rock en el Palacio»

#### Scenario: Parámetro que sobrescribe la consulta
- **WHEN** se pide `/shows?q=noche city:sevilla&city=Madrid`
- **THEN** el único resultado es «Noche de jazz»

#### Scenario: Tipo desconocido
- **WHEN** se pide `/shows?kind=opera`
- **THEN** la respuesta es 400 con un error que menciona `opera`

### Requirement: Detalle y sesiones
`GET /shows/{id}` SHALL devolver el espectáculo y `GET /shows/{id}/sessions` sus sesiones con las plazas disponibles y el precio base; un id inexistente MUST dar 404 y un id mal formado 400.

#### Scenario: Espectáculo inexistente
- **WHEN** se pide un id válido que no existe
- **THEN** la respuesta es 404 con `{"error": "not found"}`

#### Scenario: Sesiones de una película
- **WHEN** se piden las sesiones de «Estreno: El viaje»
- **THEN** hay 2 sesiones con 60 butacas disponibles cada una

### Requirement: Publicación
`POST /shows` SHALL publicar un espectáculo con identificadores nuevos y el precio base (`price`, en céntimos) de cada sesión y responder 201 con el espectáculo y su URL en `Location`; MUST responder 422 si no hay sesiones, alguna sesión no es futura, algún aforo está vacío, algún precio es negativo o el título o la ciudad están en blanco, y 400 si el JSON no se puede leer.

#### Scenario: Publicar y consultar
- **WHEN** se publica un concierto con una sesión futura
- **THEN** la respuesta es 201 y el espectáculo se encuentra en la URL de `Location`

#### Scenario: Sesión pasada
- **WHEN** se publica un espectáculo con una sesión anterior a la hora actual
- **THEN** la respuesta es 422 y el error indica que la sesión es pasada

### Requirement: Identificador de correlación
Toda respuesta SHALL llevar la cabecera `x-correlation-id`: la recibida en la petición o, si no venía, un UUID nuevo; y la traza de la petición MUST incluirlo.

#### Scenario: Petición sin identificador
- **WHEN** una petición no trae `x-correlation-id`
- **THEN** la respuesta trae uno nuevo con formato UUID

#### Scenario: Petición con identificador
- **WHEN** una petición trae `x-correlation-id: abc-123`
- **THEN** la respuesta trae `abc-123`
