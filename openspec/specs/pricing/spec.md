# pricing Specification

## Purpose

Calcular el precio de las entradas con una política distinta por tipo de espectáculo, sin coma flotante.

## Requirements

### Requirement: Política por tipo de espectáculo
El sistema SHALL tener una política de precio para cada tipo de espectáculo: precio fijo para cine, precio dinámico según ocupación para conciertos y descuento por abono para eventos deportivos. Pedir el total de un tipo sin política MUST fallar con un error que nombra el tipo.

#### Scenario: Cine a precio fijo
- **WHEN** se piden 2 entradas de cine con precio base 9,00 € y cualquier ocupación
- **THEN** el total es 18,00 €

#### Scenario: Tipo sin política
- **WHEN** el mapa de políticas no contiene conciertos y se pide un total de concierto
- **THEN** el cálculo falla con «no hay política de precio»

### Requirement: Precio dinámico acotado
El precio dinámico SHALL crecer de forma lineal con la ocupación y MUST quedar siempre entre el precio base y el precio base más el recargo máximo.

#### Scenario: Recinto lleno
- **WHEN** el precio base es 40,00 €, el recargo máximo 50 % y la ocupación 100 %
- **THEN** el precio unitario es 60,00 €

#### Scenario: Monotonía
- **WHEN** la ocupación sube
- **THEN** el precio unitario no baja

### Requirement: Descuento por abono
El descuento de abono SHALL aplicarse solo cuando se compran al menos el número mínimo de sesiones.

#### Scenario: Abono de temporada
- **WHEN** el descuento es 20 %, el mínimo 3 sesiones, el precio base 50,00 € y se compran 3 sesiones
- **THEN** el precio unitario es 40,00 €

#### Scenario: Pocas sesiones
- **WHEN** con la misma política se compran 2 sesiones
- **THEN** el precio unitario es 50,00 €

### Requirement: Importes sin desbordamiento silencioso
Cualquier total que no quepa en el tipo de dinero MUST devolver un error de importe excesivo en lugar de dar la vuelta.

#### Scenario: Total desbordado
- **WHEN** el precio unitario multiplicado por la cantidad supera el máximo representable
- **THEN** el cálculo falla con «importe demasiado grande»
