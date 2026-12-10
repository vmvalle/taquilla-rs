# booking-store Specification

## Purpose

Reservar plazas de una sesión sin sobreventa, de forma idempotente, y devolverlas cuando la reserva caduca.

## Requirements

### Requirement: Sin sobreventa
`BookingStore::reserve` SHALL tomar las plazas y crear la reserva pendiente en una sola transacción, y la suma de plazas de las reservas confirmadas MUST coincidir con `sold` y no superar el aforo con cualquier `Strategy`.

#### Scenario: Mil compradores, cien plazas
- **WHEN** 1.000 compradores piden 1 plaza a la vez de una sesión de 100, con un *pool* de 20 conexiones
- **THEN** se venden exactamente 100 plazas con cada estrategia

#### Scenario: Cantidades variables
- **WHEN** 1.000 compradores piden de 1 a 4 plazas a la vez de una sesión de 100
- **THEN** se venden entre 97 y 100 plazas y coinciden con las reservas creadas

#### Scenario: Motivo del rechazo
- **WHEN** se piden 3 plazas de una sesión con 2 libres, o de una sesión inexistente
- **THEN** el error es `InsufficientCapacity { requested: 3, available: 2 }` o `SessionNotFound`

### Requirement: Idempotencia
Dos peticiones con la misma `idempotency_key` MUST crear una sola reserva y descontar las plazas una sola vez; las repetidas SHALL devolver la reserva original con `replayed` verdadero.

#### Scenario: Reintento
- **WHEN** se envía dos veces la misma compra de 2 plazas
- **THEN** ambas respuestas tienen el mismo id y `sold` es 2

#### Scenario: Reintentos simultáneos
- **WHEN** se envían 20 copias de la misma compra de 3 plazas a la vez
- **THEN** todas devuelven el mismo id y `sold` es 3

### Requirement: Precio de la reserva
El total SHALL calcularse con la política de precio del tipo de espectáculo, el precio base de la sesión y la ocupación anterior a la reserva.

#### Scenario: Concierto a medio llenar
- **WHEN** se reservan 5 plazas de un concierto de 10 plazas a 10 € y después 1 más
- **THEN** la primera reserva cuesta 50 € y la segunda 12,50 €

### Requirement: Expiración
`release_expired` SHALL marcar como `expired` las reservas pendientes cuya retención terminó y devolver sus plazas en la misma sentencia, saltándose las filas bloqueadas por otras transacciones.

#### Scenario: Plazas devueltas
- **WHEN** caducan 2 reservas de 5 plazas en una sesión de 10 llena
- **THEN** `release_expired` informa de 2 reservas y 10 plazas, `sold` vuelve a 0 y una nueva reserva cabe

#### Scenario: Antes de tiempo
- **WHEN** se ejecuta `release_expired` antes de que termine la retención
- **THEN** no cambia nada
