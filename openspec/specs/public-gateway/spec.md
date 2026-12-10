# public-gateway Specification

## Purpose

Ser la única puerta pública: API REST de reservas que traduce a gRPC.

## Requirements

### Requirement: Rutas de reservas
El *gateway* SHALL ofrecer `POST /bookings` (con cabecera `Idempotency-Key` obligatoria), `GET /bookings/{id}` y `DELETE /bookings/{id}`; MUST responder 201 con `Location` para una reserva nueva y 200 con la original si la clave ya se usó.

#### Scenario: Reserva nueva
- **WHEN** se envía `POST /bookings` con una clave nueva
- **THEN** la respuesta es 201 con `Location: /bookings/{id}` y estado `pending`

#### Scenario: Clave repetida
- **WHEN** se repite una clave ya usada
- **THEN** la respuesta es 200 con la reserva original

#### Scenario: Sin clave
- **WHEN** falta `Idempotency-Key`
- **THEN** la respuesta es 400 y `booking` no recibe la llamada

### Requirement: Traducción de errores
Los códigos gRPC SHALL traducirse a HTTP: `NOT_FOUND` 404, `INVALID_ARGUMENT` 422, `RESOURCE_EXHAUSTED` y `FAILED_PRECONDITION` 409, `UNAVAILABLE` 503, `DEADLINE_EXCEEDED` 504 y el resto 500; las respuestas 5xx MUST omitir el mensaje interno.

#### Scenario: Agotado
- **WHEN** `booking` responde `RESOURCE_EXHAUSTED`
- **THEN** el *gateway* responde 409 con el mensaje del dominio

#### Scenario: Servicio caído
- **WHEN** `booking` responde `UNAVAILABLE`
- **THEN** el *gateway* responde 503 con `{"error": "service unavailable"}`

### Requirement: Plazos y correlación
Cada llamada unaria SHALL llevar un plazo de 2 segundos y el `x-correlation-id` de la petición como metadato gRPC.

#### Scenario: Correlación
- **WHEN** una petición llega con `x-correlation-id: test-correlation`
- **THEN** `booking` recibe ese valor en sus metadatos

### Requirement: Disponibilidad por SSE
`GET /sessions/{id}/availability` SHALL reenviar el *stream* gRPC como *Server-Sent Events* `availability`, sin plazo, hasta que el cliente o el servidor lo cierren.

#### Scenario: Dos cambios
- **WHEN** `booking` envía dos mensajes y cierra el *stream*
- **THEN** la respuesta `text/event-stream` contiene dos eventos `availability`
