# booking-grpc Specification

## Purpose

Exponer el núcleo de reservas por gRPC a los servicios internos.

## Requirements

### Requirement: Operaciones de reserva
El servicio `taquilla.booking.v1.Booking` SHALL ofrecer `ReserveTickets`, `GetBooking`, `CancelBooking` y `ConfirmPayment` sobre `BookingStore`; las transiciones MUST respetar la tabla del dominio.

#### Scenario: Reservar y leer
- **WHEN** se reservan 2 plazas de una sesión de cine a 9 €
- **THEN** la respuesta es `PENDING`, con total de 1.800 céntimos y caducidad a los 10 minutos, y `GetBooking` devuelve lo mismo

#### Scenario: Pagar dos veces
- **WHEN** se confirma el pago de una reserva ya pagada
- **THEN** el código es `FAILED_PRECONDITION`

#### Scenario: Pago tardío
- **WHEN** se confirma el pago de una reserva pendiente cuya retención ya terminó
- **THEN** el código es `FAILED_PRECONDITION` y el mensaje menciona `Expired`

### Requirement: Códigos de estado
Cada `BookingError` SHALL traducirse a un código gRPC: `NOT_FOUND`, `INVALID_ARGUMENT`, `RESOURCE_EXHAUSTED`, `FAILED_PRECONDITION`, `UNAVAILABLE` o `INTERNAL`; los errores internos MUST responder sin detalles.

#### Scenario: Aforo insuficiente
- **WHEN** se piden 3 plazas de una sesión con 2
- **THEN** el código es `RESOURCE_EXHAUSTED`

#### Scenario: Identificador inválido
- **WHEN** `session_id` no es un UUID o falta la clave de idempotencia
- **THEN** el código es `INVALID_ARGUMENT`

### Requirement: Disponibilidad en streaming
`WatchAvailability` SHALL enviar primero las plazas libres actuales de la sesión y después cada cambio causado por reservas, cancelaciones o expiraciones.

#### Scenario: Reservar y cancelar
- **WHEN** un cliente observa una sesión de 10 plazas, se reservan 4 y se cancela esa reserva
- **THEN** recibe 10, 6 y 10

### Requirement: Salud y reflexión
El servidor SHALL publicar el protocolo `grpc.health.v1` y la reflexión del esquema; `taquilla-booking --health` MUST salir con código 0 solo si el servicio responde `SERVING`.

#### Scenario: Comprobación de salud
- **WHEN** el servicio está arrancado y se ejecuta `taquilla-booking --health`
- **THEN** imprime `SERVING` y sale con código 0
