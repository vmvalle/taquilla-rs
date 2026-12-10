# Proposal

## Why

Empieza la fase de servicios. El cobro es lento y puede fallar, las reservas sin pagar deben caducar solas y los servicios deben apagarse sin dejar cobros a medias. Son los casos naturales para enseñar `async`/`.await`, Tokio, canales, semáforos, `select!`, cancelación y tiempo virtual en tests.

## What Changes

- Nuevo crate `services/payments` (biblioteca y binario `taquilla-payments`).
- Trait `PaymentGateway` con método asíncrono (`impl Future + Send`) y `SimulatedGateway` determinista; `charge_with_timeout`.
- `process_charges`: cola sobre un canal acotado, máximo de cobros en vuelo con `Semaphore`, tareas en `JoinSet`, resumen de resultados y apagado ordenado con `CancellationToken`.
- `Clock`, `SystemClock` y `ManualClock`; `expire_overdue` y `expiration_loop` periódico.
- Binario de práctica con apagado por Ctrl+C y ejemplo `blocking_runtime` que mide el efecto de bloquear el runtime.
- Dependencias del workspace: `tokio`, `tokio-util`, `tracing`, `tracing-subscriber`.
- Capítulo 09 del curso.

## Capabilities

### New Capabilities
- `payment-processing`: cobro de reservas con límite de concurrencia, plazo y apagado ordenado.
- `booking-expiration`: caducidad periódica de reservas pendientes vencidas.

### Modified Capabilities
- Ninguna.

## Impact

- `chrono` con la *feature* `clock` solo en `taquilla-payments`; el dominio sigue sin acceso al reloj del sistema.
