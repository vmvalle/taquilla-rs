# La saga de venta paso a paso

Anexo del [capítulo 15](15-saga-servicios.md). Cada flecha entre servicios es un evento que pasa por el outbox del emisor y por NATS JetStream (capítulo 14). Cada caja es una transacción local.

## Camino feliz

```mermaid
sequenceDiagram
    participant G as gateway
    participant B as booking
    participant P as payments
    participant T as tickets
    participant N as notifications
    G->>B: ReserveTickets (gRPC)
    B->>B: toma plazas, reserva pending
    B-->>P: SeatsReserved
    P->>P: fila en charges, cobro en la pasarela
    P-->>B: PaymentConfirmed
    B->>B: pending → paid
    B-->>T: BookingPaid
    T->>T: entradas firmadas
    T-->>B: TicketIssued
    T-->>N: TicketIssued
    B->>B: paid → issued
    N->>N: aviso «tus entradas están listas»
```

## Compensación: pago rechazado

```mermaid
sequenceDiagram
    participant B as booking
    participant P as payments
    participant N as notifications
    B-->>P: SeatsReserved
    P->>P: la pasarela rechaza, charges = rejected
    P-->>B: PaymentRejected
    B->>B: pending → cancelled, devuelve las plazas
    B-->>P: BookingCancelled (reason)
    B-->>N: BookingCancelled (reason)
    P->>P: no hay cobro confirmado: nada que devolver
    N->>N: aviso «tu reserva se ha cancelado»
```

Si `PaymentRejected` llega dos veces, la segunda `cancel_in` encuentra la reserva ya cancelada: transición inválida, que el *handler* trata como hecha. Las plazas no se devuelven dos veces.

## Pago tardío

`payments` estuvo caído y la reserva caducó antes del cobro.

```mermaid
sequenceDiagram
    participant B as booking
    participant P as payments
    participant N as notifications
    B->>B: (reloj) pending → expired, devuelve las plazas
    B-->>N: BookingExpired
    Note over P: vuelve a arrancar
    B-->>P: SeatsReserved (pendiente desde antes)
    P->>P: cobra
    P-->>B: PaymentConfirmed
    B->>B: la reserva está expired: no cambia
    B-->>P: RefundRequested
    P->>P: confirmed → refunded
    P-->>N: PaymentRefunded
    N->>N: avisos «reserva caducada» y «te hemos devuelto…»
```

## Cancelación de una reserva pagada

Un cliente cancela por la API una reserva ya pagada (`paid → cancelled` es una transición válida).

```mermaid
sequenceDiagram
    participant G as gateway
    participant B as booking
    participant P as payments
    participant N as notifications
    G->>B: CancelBooking (gRPC)
    B->>B: paid → cancelled, devuelve las plazas
    B-->>P: BookingCancelled
    B-->>N: BookingCancelled
    P->>P: confirmed → refunded
    P-->>N: PaymentRefunded
```

Si `tickets` ya había emitido las entradas, `TicketIssued` llega a una reserva cancelada: `booking` lo anota como aviso y no cambia nada. Anular esas entradas sería el siguiente paso (experimento 3 del capítulo).

## Qué pasa si un servicio muere

| Muere… | Mientras… | Qué ocurre |
|--------|-----------|------------|
| `booking` | reserva | La transacción no se confirma: ni plazas tomadas ni evento |
| `booking` | después del `commit` | El evento está en el outbox; el *relay* lo publica al volver |
| `payments` | cobra | La transacción (y la fila de `charges`) se deshace; el mensaje vuelve tras `ack_wait` |
| `payments` | tras el `commit`, antes del `ack` | El mensaje vuelve; `processed_events` lo marca como duplicado |
| `tickets` | emite | Igual que `payments`: o todo o nada, y la reentrega lo completa |
| NATS | cualquier momento | Los eventos esperan en cada outbox; el *relay* los publica al volver |
| cualquiera | durante mucho tiempo | Las reservas sin pagar caducan con el reloj; si el pago llega después, se devuelve |
