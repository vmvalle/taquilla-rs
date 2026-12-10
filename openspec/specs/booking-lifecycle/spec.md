# booking-lifecycle Specification

## Purpose

Garantizar que cada reserva recorre únicamente las transiciones permitidas del ciclo pendiente, pagada, emitida, expirada o cancelada.

## Requirements

### Requirement: Transiciones permitidas
Una reserva SHALL admitir solo estas transiciones: pendiente a pagada, expirada o cancelada; pagada a emitida o cancelada. Los estados emitida, expirada y cancelada MUST ser terminales.

#### Scenario: Flujo feliz
- **WHEN** una reserva pendiente se paga y después se emiten 3 entradas
- **THEN** su estado es emitida con 3 entradas

#### Scenario: Transición inválida
- **WHEN** se intenta pagar una reserva expirada
- **THEN** la operación falla indicando el estado de origen y el de destino, y el estado no cambia

### Requirement: Caducidad con reloj inyectado
El sistema SHALL determinar si una reserva pendiente ha vencido comparando su fecha de caducidad con un instante proporcionado por quien llama.

#### Scenario: Justo en la fecha de caducidad
- **WHEN** el instante proporcionado es igual a la fecha de caducidad
- **THEN** la reserva se considera vencida
