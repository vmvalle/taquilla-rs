# Spec Delta

## MODIFIED Requirements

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
