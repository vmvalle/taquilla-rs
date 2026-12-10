# Proposal

## Why

Existen la reserva (módulos 12 y 13) y el bus (módulo 14), pero el negocio no termina: falta cobrar, emitir entradas que no se puedan falsificar y avisar al comprador, y decidir qué pasa cuando algo falla. Es donde se demuestra la calidad de un sistema distribuido.

## What Changes

- Saga coreografiada: `payments` cobra con `SeatsReserved`; `booking` aplica `PaymentConfirmed` (o pide reembolso si llegó tarde), compensa `PaymentRejected` y marca `TicketIssued`; `tickets` emite con `BookingPaid`; `notifications` avisa de cada final.
- Eventos nuevos `BookingPaid`, `RefundRequested` y `PaymentRefunded`; `BookingCancelled` gana `reason` opcional.
- `payments` pasa a ser un servicio consumidor; el programa de práctica del módulo 09 queda como ejemplo `charge_queue`.
- Servicios nuevos `tickets` (HMAC-SHA256 con rotación de claves, QR en SVG, validación de un solo uso) y `notifications`.
- Crate `taquilla-service` con el arranque común; `bus::spawn_consumer`, `connect_from_env` y `spawn_relay`.
- Migración `0005_saga.sql`: `charges`, `tickets` y `notifications`.
- Crate de pruebas `taquilla-saga-tests`: bus en proceso, invariantes y reinicio con NATS.
- Capítulo 15, anexo de diagramas y notas de evolución en los capítulos 09 y 14.

## Capabilities

### New Capabilities
- `sale-saga`: el flujo de venta entre servicios y sus compensaciones.
- `signed-tickets`: entradas firmadas y su validación.

### Modified Capabilities
- Ninguna.

## Impact

- Dependencias: `hmac`, `sha2`, `hex` y `qrcode`.
- Configuración: `TICKETS_KEYS` (obligatoria en `tickets`), `TICKETS_ADDR`.
