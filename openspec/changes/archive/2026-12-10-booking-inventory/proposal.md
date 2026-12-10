# Proposal

## Why

Taquilla se presenta como microservicios en un monorepo, pero `booking` escribía en `sessions.sold`, una columna de una tabla del catálogo: dos servicios compartían un dato que cambia en cada venta. Víctor pidió quitar esa excepción para que cada servicio sea dueño de sus datos.

## What Changes

- `booking` tiene su propia tabla `inventory` (sesión, tipo de espectáculo, aforo, vendidas, precio base, versión). Las tres estrategias de reserva, la expiración y la saga leen y escriben solo ahí.
- `ShowPublished` lleva las sesiones publicadas (`PublishedSession`): transferencia de estado en el evento. El consumidor `booking` se suscribe a `taquilla.catalog.show_published` y da de alta las sesiones en su inventario; repetir el evento no toca las ventas.
- Migración `0006_booking_inventory.sql`: crea `inventory`, copia las sesiones existentes con sus ventas, apunta la clave foránea de `bookings` a `inventory` y quita `sold`, `version` y su *constraint* de `sessions`.
- `durable_consumer` crea o actualiza el consumidor de JetStream, para que un consumidor que ya existía reciba el tema nuevo.
- Curso: capítulos 11 a 15, anexo de estrategias, glosario y página de arquitectura (sin la excepción).

## Capabilities

### New Capabilities
- Ninguna.

### Modified Capabilities
- `booking-store`: las plazas vendidas viven en el inventario de booking, alimentado por eventos.
- `catalog-persistence`: las sesiones del catálogo ya no guardan ventas.
- `domain-events`: `ShowPublished` transporta las sesiones.
- `event-delivery`: un consumidor duradero existente adopta los temas nuevos.

## Impact

- Base de datos: migración nueva; las publicadas no se editan.
- Un `ShowPublished` antiguo sin sesiones se sigue leyendo (lista vacía).
- Sin NATS, booking solo conoce las sesiones copiadas por la migración o dadas de alta con `inventory::stock_show` (tests, ejemplos y *bench*).
