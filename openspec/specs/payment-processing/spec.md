# payment-processing Specification

## Purpose

Cobrar reservas a través de una pasarela externa lenta sin saturarla, con un plazo por cobro y sin perder resultados al apagar el servicio.

## Requirements

### Requirement: Plazo por cobro
Cada cobro SHALL tener un plazo; si la pasarela no responde a tiempo, el resultado MUST ser «tiempo agotado», distinto de «rechazado».

#### Scenario: Pasarela lenta
- **WHEN** la pasarela tarda 399 ms y el plazo es 200 ms
- **THEN** el cobro termina con tiempo agotado a los 200 ms

#### Scenario: Pasarela que rechaza
- **WHEN** la pasarela rechaza la reserva
- **THEN** el resultado es «rechazado»

### Requirement: Límite de cobros simultáneos
La cola SHALL procesar las peticiones en paralelo y MUST NOT tener en vuelo más cobros que el máximo configurado.

#### Scenario: Mil cobros con límite 50
- **WHEN** llegan 1 000 peticiones con un máximo de 50 en vuelo
- **THEN** se cobran las 1 000 y nunca hay más de 50 a la vez

### Requirement: Apagado ordenado
Al pedir el apagado, la cola SHALL dejar de aceptar peticiones, MUST esperar a que terminen los cobros en vuelo y SHALL informar de cuántas peticiones quedaron sin empezar.

#### Scenario: Apagado con cobros en vuelo
- **WHEN** hay 10 cobros en vuelo y 90 peticiones en el canal y se pide el apagado
- **THEN** los 10 cobros terminan pagados, 90 peticiones constan como no iniciadas y el canal deja de aceptar peticiones
