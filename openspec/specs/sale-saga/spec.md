# sale-saga Specification

## Purpose

Cerrar la venta entre booking, payments, tickets y notifications con eventos, compensando los fallos.

## Requirements

### Requirement: Camino feliz
Una reserva cuyo pago se confirma SHALL acabar `issued`, con un cobro confirmado, tantas entradas como plazas y un aviso al comprador.

#### Scenario: Dos plazas
- **WHEN** se reservan 2 plazas y la pasarela acepta
- **THEN** la reserva queda `issued`, `charges` está `confirmed`, hay 2 entradas y un aviso `tickets_ready`

### Requirement: Efectos una sola vez
Cada consumidor SHALL aplicar cada efecto una vez aunque reciba el mismo evento varias veces o el mismo hecho con otro identificador.

#### Scenario: Cinco veces
- **WHEN** todos los eventos de una venta se entregan cinco veces más y `SeatsReserved` se republica con otro id
- **THEN** la pasarela recibe un único cobro, hay un juego de entradas y un aviso

### Requirement: Compensación por pago rechazado
Un `PaymentRejected` SHALL cancelar la reserva y devolver sus plazas; repetirlo MUST NOT devolver plazas de más.

#### Scenario: Rechazo
- **WHEN** la pasarela rechaza una reserva de 4 plazas en una sesión con 5 vendidas
- **THEN** la reserva queda `cancelled`, quedan 1 vendida y un aviso con el motivo; un segundo rechazo no cambia nada

### Requirement: Pago tardío
Un pago confirmado de una reserva caducada o cancelada SHALL dejarla como está y MUST provocar un reembolso.

#### Scenario: Caducada antes del cobro
- **WHEN** la reserva caduca y después se cobra
- **THEN** sigue `expired`, el cobro queda `refunded`, no hay entradas y se avisa de la caducidad y del reembolso

### Requirement: Desorden
Un evento sobre una reserva aún no visible SHALL fallar sin dejar registro y MUST reintentarse.

#### Scenario: Rechazo adelantado
- **WHEN** `PaymentRejected` llega mientras la transacción de la reserva no se ha confirmado
- **THEN** la entrega falla con veredicto de reintento, y tras confirmarse la reserva el reintento la cancela

### Requirement: Convergencia e invariantes
Tras procesar todos los eventos, ninguna reserva SHALL quedar `pending` ni `paid`, y MUST cumplirse: entradas por sesión ≤ aforo; vendidas = plazas de reservas vivas; reserva emitida ⇔ `quantity` entradas; reserva pagada o emitida ⇔ cobro confirmado.

#### Scenario: Dieciséis compradores
- **WHEN** compran dieciséis clientes con rechazos y caducidades mezclados
- **THEN** todas las reservas están `issued`, `cancelled` o `expired` y no hay violaciones

### Requirement: Reinicio
Un consumidor duradero detenido a mitad de un lote SHALL continuar al arrancar sin perder ni repetir efectos.

#### Scenario: Payments se reinicia
- **WHEN** payments se detiene tras unos cobros de un lote de 20 y vuelve a arrancar
- **THEN** hay 20 cobros y la pasarela recibió 20 llamadas
