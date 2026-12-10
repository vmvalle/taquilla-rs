# Spec Delta

## ADDED Requirements

### Requirement: Consumidor actualizable
Arrancar un consumidor duradero SHALL crearlo si no existe o actualizar su configuración si existe, de modo que un tema añadido a su lista MUST recibirse sin borrar el consumidor.

#### Scenario: Tema nuevo
- **WHEN** el consumidor `booking` ya existía con tres temas y arranca con cuatro
- **THEN** recibe también los mensajes del cuarto tema
