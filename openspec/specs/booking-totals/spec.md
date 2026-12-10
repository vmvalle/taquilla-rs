# booking-totals Specification

## Purpose

Calcular el importe de una reserva a partir de sus líneas y garantizar que una reserva pendiente solo puede pagarse una vez.

## Requirements

### Requirement: Total de una reserva
El sistema SHALL calcular el total de una reserva como la suma de cantidad por precio unitario de cada línea, sin modificar ni consumir las líneas.

#### Scenario: Varias líneas
- **WHEN** una reserva tiene 2 entradas de pista a 45,00 € y 3 de grada a 20,00 €
- **THEN** el total es 150,00 € (15 000 céntimos)

#### Scenario: Sin líneas
- **WHEN** la reserva no tiene líneas
- **THEN** el total es 0

### Requirement: Pago único
Pagar una reserva pendiente SHALL producir una reserva pagada con el mismo identificador, las mismas líneas y el total calculado, y la reserva pendiente MUST dejar de estar disponible.

#### Scenario: Conserva el identificador
- **WHEN** se paga la reserva pendiente 42
- **THEN** la reserva pagada tiene el identificador 42 y su total

#### Scenario: Doble pago
- **WHEN** el código intenta pagar dos veces la misma reserva pendiente
- **THEN** el programa no compila (error E0382)

### Requirement: Normalización de códigos
El sistema SHALL normalizar los códigos introducidos por usuarios eliminando espacios en los extremos y pasándolos a mayúsculas.

#### Scenario: Código con espacios
- **WHEN** se normaliza `"  jazz-2026 \n"`
- **THEN** el resultado es `"JAZZ-2026"`
