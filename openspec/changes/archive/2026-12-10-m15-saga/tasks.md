# Tasks

## 1. Eventos y base

- [x] 1.1 Eventos `BookingPaid`, `RefundRequested`, `PaymentRefunded`; `reason` en `BookingCancelled`
- [x] 1.2 Migración `0005_saga.sql`
- [x] 1.3 `taquilla-service` y `bus::spawn_consumer`

## 2. Servicios

- [x] 2.1 `booking`: `settle_payment`, `cancel_in`, `issue_in` y `BookingHandler`; consumidor en `main`
- [x] 2.2 `payments`: `PaymentsHandler` (cobro y reembolso); demo del módulo 09 como ejemplo
- [x] 2.3 `tickets`: firma, emisión, API y QR; tests de firma y de puerta
- [x] 2.4 `notifications`

## 3. Pruebas

- [x] 3.1 Bus en proceso e invariantes
- [x] 3.2 Duplicados, rechazo, pago tardío, desorden y convergencia
- [x] 3.3 Reinicio de payments con NATS
- [x] 3.4 Prueba manual con los cinco servicios y el gateway

## 4. Curso

- [x] 4.1 Capítulo 15, anexo de diagramas, glosario y notas en los capítulos 09 y 14
