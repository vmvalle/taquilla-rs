# domain-api Specification

## Purpose

Mantener una API pública de `taquilla-domain` pequeña, estable ante reorganizaciones internas y documentada.

## Requirements

### Requirement: Fachada en la raíz
`Money`, `ShowId`, `SessionId`, `BookingId`, `BookingError`, el repositorio de espectáculos y las validaciones de reserva SHALL ser accesibles desde la raíz del crate, y sus módulos de origen MUST no ser accesibles desde fuera.

#### Scenario: Importación desde la raíz
- **WHEN** un cliente importa `taquilla_domain::Money`
- **THEN** compila

#### Scenario: Módulo interno
- **WHEN** un cliente importa `taquilla_domain::money::Money`
- **THEN** no compila porque el módulo es privado

### Requirement: Documentación completa
Todo elemento público, incluidos campos y variantes, MUST tener comentario de documentación, y la documentación MUST generarse sin avisos.

#### Scenario: Campo sin documentar
- **WHEN** un cambio añade un campo público sin `///`
- **THEN** la integración continua falla

### Requirement: Compra completa con la API pública
La API pública SHALL permitir encontrar una sesión, calcular el precio, reservar plazas, pagar y emitir entradas sin acceder a elementos privados.

#### Scenario: Concierto con dos entradas
- **WHEN** se piden 2 entradas de pista para «Rock en el Palacio» al 60 % de ocupación
- **THEN** el total es 117,00 € y la reserva termina emitida con 2 entradas

#### Scenario: Reserva caducada
- **WHEN** una reserva pendiente supera su plazo y caduca
- **THEN** pagarla falla con «invalid transition from Expired to Paid»
