# Spec Delta

## ADDED Requirements

### Requirement: Consumo concurrente con límite
Un consumidor SHALL atender a la vez como máximo los eventos que declare su *handler* (uno por defecto), y al apagarse MUST dejar de tomar mensajes y terminar los que tenga en curso.

#### Scenario: Handler lento con límite 4
- **WHEN** hay doce eventos pendientes y el *handler* tarda 100 ms y declara un límite de 4
- **THEN** llega a haber exactamente 4 eventos en curso a la vez, nunca más, y se aplican los doce
