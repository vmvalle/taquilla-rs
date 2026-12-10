# Proposal

## Why

El primer cálculo de negocio de Taquilla, el total de una reserva, se invoca muchas veces y no debe copiar las líneas. Además, una reserva pendiente no debería poder pagarse dos veces. Son el pretexto perfecto para enseñar *ownership*, préstamos y *slices*, el tema que más condiciona el resto del curso.

## What Changes

- `BookingLine` y `total_cents(&[BookingLine])` en `taquilla-domain`, sin copias.
- `PendingBooking::pay(self) -> PaidBooking`: la transición consume la reserva pendiente.
- Ayudantes de texto `normalize_code(&str) -> String` y `first_word(&str) -> &str`.
- Anexo `docs/curso/errores-ownership.md` con E0382, E0499 y E0106/E0515, compilado como doctest `compile_fail`.
- Capítulo 02 del curso.

## Capabilities

### New Capabilities
- `booking-totals`: total de una reserva y transición de pendiente a pagada.

### Modified Capabilities
- Ninguna.

## Impact

- Nuevos módulos `booking` y `text` en `crates/domain`. Sin dependencias nuevas.
