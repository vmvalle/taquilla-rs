# Design

## Context

`BookingStore` (módulo 12) ya reserva sin sobreventa y de forma idempotente. Faltan el acceso de red y la observación de la disponibilidad en tiempo real.

## Goals / Non-Goals

**Goals:**
- Contrato versionado (`v1`) que pueda evolucionar sin romper clientes.
- Errores con semántica: el cliente sabe si reintentar, corregir o desistir.
- Un consumidor lento del *stream* no frena a los demás.

**Non-Goals:**
- Autenticación del *gateway* (fuera del alcance del curso).
- Comprobación de salud en `docker compose` (módulo 16, con `--health`).

## Decisions

- **`fn status(BookingError) -> Status` en lugar de `From`.** La regla del huérfano impide implementar un *trait* ajeno para un tipo ajeno; la función es la salida más simple.
- **`Storage` → `UNAVAILABLE`** (503), no `INTERNAL`: es transitorio y reintentable.
- **`broadcast` con búfer por suscriptor** y `Lagged` ignorado: solo importa el último valor. Suscripción antes de leer el estado actual.
- **Transiciones decididas por el dominio** (`check_transition`) aunque el estado viva en PostgreSQL; filas bloqueadas con `for update` para que pago y cancelación no se crucen.
- **Pago tardío**: una reserva pendiente vencida se trata como `Expired` aunque la expiración aún no haya pasado.
- **`connect_lazy`** en el *gateway*: arranca aunque `booking` no esté listo.
- **`201` para una reserva nueva y `200` para una clave repetida**, con la reserva original.
- **Tests del *gateway* contra un servidor falso** que implementa el *trait* generado: sin base de datos y con la traducción completa.

## Risks / Trade-offs

- [`protoc` como requisito] → documentado en el README e instalado en CI.
- [El *stream* no tiene plazo] → se cancela al desconectarse el cliente.
