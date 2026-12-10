# Design

## Context

Cuatro servicios deben cerrar una venta sin transacción común. Los eventos llegan al menos una vez, pueden desordenarse y cualquier servicio puede caer.

## Goals / Non-Goals

**Goals:**
- Toda reserva termina en un estado final (`issued`, `cancelled` o `expired`).
- Cada efecto (cobro, entradas, reembolso, devolución de plazas) ocurre una vez.
- Entradas verificables sin consultar a nadie e imposibles de falsificar sin la clave.

**Non-Goals:**
- Anular entradas de una reserva cancelada después de pagarla.
- Envío real de correo.
- Orquestador central.

## Decisions

- **`tickets` escucha `BookingPaid`, no `PaymentConfirmed`.** `booking` decide si un pago vale; así no se emiten entradas para una reserva caducada.
- **Pago tardío → `RefundRequested`** publicado por `booking`; `payments` reembolsa también con `BookingCancelled` (cancelación de una reserva pagada).
- **Doble idempotencia en `payments`**: `processed_events` por evento y `charges` con la reserva como clave, insertada antes de llamar a la pasarela.
- **La llamada a la pasarela dentro de la transacción**: bloquea la fila de `charges` y serializa entregas simultáneas; a cambio, la transacción dura lo que la pasarela (plazo de 2 s).
- **Compensación idempotente** por el estado de la reserva, con la fila bloqueada.
- **Funciones `*_in(&mut PgConnection, …)`** en el almacén para participar en la transacción del consumidor; los métodos de gRPC las envuelven.
- **HMAC-SHA256** con `verify_slice` (tiempo constante), código `<id>.<clave>.<firma>` para rotar claves, claves de al menos 32 bytes desde `TICKETS_KEYS` y `Debug` que no las muestra.
- **Validación con un único `update ... where used_at is null`**.
- **Pruebas con bus en proceso** para los casos deterministas y NATS real para el reinicio; `#[sqlx::test]` en lugar de `testcontainers`.
- **Una base compartida** con tablas por servicio, para simplificar el curso.

## Risks / Trade-offs

- La transacción abierta durante el cobro limita el rendimiento de `payments`.
- Sin anulación, una reserva pagada y cancelada puede conservar entradas emitidas.
- Un tiempo agotado reintenta el cobro; sin clave de idempotencia en la pasarela real podría cobrar dos veces.
