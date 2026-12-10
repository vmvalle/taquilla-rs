# Proposal

## Why

Taquilla necesita su modelo de dominio: espectáculos de tres tipos con aforos de forma distinta (zonas, butacas, general) y una reserva con un ciclo de vida estricto. Es el contexto ideal para enseñar structs, enums con datos, `match` exhaustivo y `Option`, y para contrastar dos formas de modelar estados.

## What Changes

- Módulo `show`: `ShowKind`, `Zone`, `Seat`, `Capacity` (enum con datos), `Show`, `Session` y `Capacity::total`/`zone`.
- `BookingStatus` y `Booking` con transiciones `mark_paid`, `expire`, `cancel`, `mark_issued` y `InvalidTransition`.
- Módulo `typestate` con `TypedBooking<S>` y estados sellados.
- Ejemplo `examples/domain_demo.rs`.
- Dependencia `chrono` sin reloj del sistema.
- Capítulo 03 del curso.

## Capabilities

### New Capabilities
- `show-catalog-model`: tipos de espectáculo, sesiones y aforo.
- `booking-lifecycle`: estados de la reserva y transiciones permitidas.

### Modified Capabilities
- Ninguna.

## Impact

- `crates/domain`: módulos `show`, `typestate`; ampliación de `booking`.
- Nueva dependencia del workspace: `chrono` (solo `std`).
