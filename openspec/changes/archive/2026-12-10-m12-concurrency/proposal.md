# Proposal

## Why

El requisito central de Taquilla es no vender nunca más entradas que aforo. Rust impide las *data races*, pero no las carreras lógicas de «comprobar y actuar» entre peticiones. Este módulo construye el núcleo de reservas sobre PostgreSQL y compara tres estrategias de concurrencia bajo carga.

## What Changes

- Nuevo servicio `services/booking` con `BookingStore::reserve`: toma plazas, calcula el precio con la política del módulo 05 y crea la reserva pendiente en una transacción.
- Tres estrategias configurables (`Strategy`): actualización condicional, `select ... for update` y versión optimista con reintentos limitados.
- Idempotencia por `idempotency_key` (índice `unique` y `on conflict do nothing`).
- `release_expired` con `for update skip locked` y CTE que modifican datos, ejecutada por un bucle como el del módulo 09.
- `Quota` en memoria con `AtomicU32::try_update` y un test que muestra una carrera lógica sin *data race*.
- Dominio: `Session` gana `price`; `BookingError` gana `Storage`. Migración `0003_session_price.sql`. La API del catálogo pide y devuelve el precio de cada sesión.
- Ejemplo `strategies` y anexo con las medidas. `rust-version` sube a 1.95.
- Capítulo 12 del curso y notas de evolución en los capítulos 03 y 04.

## Capabilities

### New Capabilities
- `booking-store`: reservas concurrentes sin sobreventa, idempotentes y con expiración.

### Modified Capabilities
- `catalog-api`: las sesiones llevan precio base.

## Impact

- Nuevo crate `taquilla-booking`. `taquilla-catalog` pasa a ser dependencia del *workspace* (de desarrollo para `booking`).
- El trabajo `database` del CI ejecuta también los tests de concurrencia.
