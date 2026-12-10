# Spec Delta

## ADDED Requirements

### Requirement: Cobros de la saga en paralelo
El servicio `payments` SHALL cobrar varias reservas a la vez, hasta `PAYMENTS_CONCURRENCY` (8 por defecto), sin cobrar dos veces la misma.

#### Scenario: Apertura de venta
- **WHEN** se reservan 200 plazas de golpe y cada cobro tarda entre 50 y 400 ms
- **THEN** los 200 cobros terminan en unos 7 s en lugar de 47 s, con una fila en `charges` por reserva
