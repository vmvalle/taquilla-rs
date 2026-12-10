# booking-expiration Specification

## Purpose

Liberar las plazas de las reservas que nadie pagó a tiempo, de forma periódica y según la hora de negocio.

## Requirements

### Requirement: Caducidad de reservas vencidas
En cada pasada, las reservas pendientes cuyo plazo ha vencido según el reloj de negocio SHALL marcarse como caducadas y retirarse de las pendientes; las demás MUST permanecer.

#### Scenario: Dos de tres vencidas
- **WHEN** hay reservas que vencen en 1, 5 y 10 minutos y el reloj marca el minuto 6
- **THEN** caducan las dos primeras y la tercera sigue pendiente

### Requirement: Trabajo periódico detenible
La caducidad SHALL ejecutarse periódicamente hasta que se pida su parada, y al pararse MUST informar del total de reservas caducadas.

#### Scenario: Reloj de negocio parado
- **WHEN** pasan varios periodos pero el reloj de negocio no avanza
- **THEN** no caduca ninguna reserva

#### Scenario: Parada
- **WHEN** se pide la parada tras caducar dos reservas
- **THEN** el trabajo termina e informa de 2
