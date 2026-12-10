# Proposal

## Why

Reservar entradas falla de formas que importan al negocio: cantidad inválida, aforo insuficiente, transición no permitida, sesión inexistente. Si se modelan bien ahora, traducirlas a HTTP (módulo 10) y gRPC (módulo 13) será un simple `match`. Es el momento de enseñar `Result`, `?`, `thiserror` y `anyhow`.

## What Changes

- Módulo `error` con `BookingError`, `MAX_TICKETS_PER_BOOKING`, `validate_quantity` y `reserve`.
- `LineRequest` con `FromStr` y su error `ParseLineError` (con causa encadenada).
- `InvalidTransition` implementa `std::error::Error` y se convierte en `BookingError` con `?`.
- Ejemplo `load_catalog` con `anyhow` y contexto; `data/seed.json` inicial.
- Capítulo 04 del curso.

## Capabilities

### New Capabilities
- `booking-validation`: validación de cantidades, aforo y peticiones de línea, con errores tipados.

### Modified Capabilities
- Ninguna.

## Impact

- Dependencias: `thiserror` en `taquilla-domain`; `anyhow` y `serde_json` solo como dependencias de desarrollo.
