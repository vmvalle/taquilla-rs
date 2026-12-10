# booking-validation Specification

## Purpose

Validar las peticiones de reserva y describir cada fallo con un error tipado que permita a quien llama decidir según la causa.

## Requirements

### Requirement: Cantidad por reserva
Una reserva SHALL pedir entre 1 y 8 entradas.

#### Scenario: Cantidad cero o excesiva
- **WHEN** se piden 0 o 9 entradas
- **THEN** la petición falla con «cantidad inválida» indicando el máximo 8

### Requirement: Aforo suficiente
Reservar SHALL descontar la cantidad pedida del aforo disponible y MUST fallar sin descontar nada si no hay plazas suficientes.

#### Scenario: Aforo suficiente
- **WHEN** hay 10 plazas y se piden 3
- **THEN** quedan 7

#### Scenario: Aforo insuficiente
- **WHEN** hay 2 plazas y se piden 5
- **THEN** la petición falla indicando 5 pedidas y 2 disponibles

### Requirement: Peticiones en texto
El sistema SHALL interpretar peticiones de línea con el formato `zona:cantidad` y MUST rechazar con un error específico la falta de separador, la zona vacía, la cantidad no numérica y la cantidad fuera de rango.

#### Scenario: Petición válida con espacios
- **WHEN** se interpreta `" floor : 2 "`
- **THEN** el resultado es la zona `floor` con 2 entradas

#### Scenario: Cantidad no numérica
- **WHEN** se interpreta `"floor:x"`
- **THEN** el error es «la cantidad no es un número» y conserva la causa original
