# domain-events Specification

## Purpose

Definir qué anuncia Taquilla y cómo viaja, de forma que los eventos puedan evolucionar sin romper a sus consumidores.

## Requirements

### Requirement: Sobre común
Todo evento SHALL viajar en un `Envelope` con identificador único, versión de esquema, correlación opcional, fecha y datos.

#### Scenario: Ida y vuelta
- **WHEN** se serializa a JSON un `Envelope<DomainEvent>` y se vuelve a leer
- **THEN** el resultado es igual al original

### Requirement: Representación etiquetada
`DomainEvent` SHALL serializarse con la variante en `type` y sus campos en `data`, en *snake_case*.

#### Scenario: Reserva caducada
- **WHEN** se serializa `BookingExpired`
- **THEN** el JSON es `{"type": "booking_expired", "data": {"booking_id": ...}}`

### Requirement: Evolución compatible
Un campo añadido después de la primera versión SHALL ser opcional, y un JSON antiguo sin él MUST seguir leyéndose; un tipo desconocido MUST ser un error.

#### Scenario: Evento antiguo
- **WHEN** se lee un `SeatsReserved` sin `expires_at`
- **THEN** se obtiene con `expires_at` vacío

#### Scenario: Tipo desconocido
- **WHEN** se lee un evento de tipo `refund_issued`
- **THEN** la lectura falla

### Requirement: Temas
Cada evento SHALL publicarse en `taquilla.<servicio>.<evento>`, donde el servicio es el que lo produce.

#### Scenario: Temas de booking
- **WHEN** se pide el tema de `SeatsReserved`
- **THEN** es `taquilla.booking.seats_reserved`

### Requirement: Estado en el evento de publicación
`ShowPublished` SHALL llevar, por cada sesión, su id, el tipo de espectáculo, el aforo y el precio base, para que los consumidores no tengan que leer el catálogo. Un `ShowPublished` sin sesiones MUST seguir leyéndose.

#### Scenario: Evento antiguo
- **WHEN** se lee un `ShowPublished` con solo `show_id`
- **THEN** se obtiene con la lista de sesiones vacía
