# Spec Delta

## ADDED Requirements

### Requirement: Inventario propio
Booking SHALL guardar el aforo vendido de cada sesión en su propia tabla `inventory` y MUST NOT escribir en tablas del catálogo. Las sesiones SHALL darse de alta desde el evento `ShowPublished`, una sola vez: repetir el alta MUST NOT cambiar las plazas vendidas. La tabla MUST rechazar `sold` negativo o mayor que `capacity`.

#### Scenario: Alta por evento
- **WHEN** el consumidor `booking` recibe el `ShowPublished` de un espectáculo con dos sesiones
- **THEN** ambas sesiones quedan en `inventory` con su aforo y precio, y se pueden reservar

#### Scenario: Sesión sin inventario
- **WHEN** se reserva una sesión publicada en el catálogo cuyo evento aún no ha llegado
- **THEN** el error es `SessionNotFound`

#### Scenario: Alta repetida
- **WHEN** se vende una plaza y después llega otra vez el mismo `ShowPublished`
- **THEN** `sold` sigue siendo 1

#### Scenario: Sobreventa en la base
- **WHEN** una sentencia intenta fijar `sold = capacity + 1`
- **THEN** PostgreSQL la rechaza por el *constraint* `inventory_sold_within_capacity`

## MODIFIED Requirements

### Requirement: Sin sobreventa
`BookingStore::reserve` SHALL tomar las plazas del inventario de booking y crear la reserva pendiente en una sola transacción, y la suma de plazas de las reservas confirmadas MUST coincidir con `inventory.sold` y no superar el aforo con cualquier `Strategy`.

#### Scenario: Mil compradores, cien plazas
- **WHEN** 1.000 compradores piden 1 plaza a la vez de una sesión de 100, con un *pool* de 20 conexiones
- **THEN** se venden exactamente 100 plazas con cada estrategia

#### Scenario: Cantidades variables
- **WHEN** 1.000 compradores piden de 1 a 4 plazas a la vez de una sesión de 100
- **THEN** se venden entre 97 y 100 plazas y coinciden con las reservas creadas

#### Scenario: Motivo del rechazo
- **WHEN** se piden 3 plazas de una sesión con 2 libres, o de una sesión inexistente
- **THEN** el error es `InsufficientCapacity { requested: 3, available: 2 }` o `SessionNotFound`
