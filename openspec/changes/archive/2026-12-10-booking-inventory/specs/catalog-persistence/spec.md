# Spec Delta

## MODIFIED Requirements

### Requirement: Esquema versionado
El esquema SHALL definirse con migraciones SQL numeradas en `migrations/` que el servicio MUST aplicar al arrancar; la tabla `sessions` MUST describir solo lo publicado (fecha, distribución, aforo y precio) y MUST NOT guardar plazas vendidas, que son de booking.

#### Scenario: Sesiones sin ventas
- **WHEN** se aplican todas las migraciones
- **THEN** `sessions` no tiene las columnas `sold` ni `version`, e `inventory` conserva las ventas que hubiera

#### Scenario: Sobreventa en la base
- **WHEN** una sentencia intenta fijar `sold = capacity + 1` en una sesión
- **THEN** la columna no existe en `sessions`; el *constraint* equivalente es `inventory_sold_within_capacity`, en la tabla de booking
