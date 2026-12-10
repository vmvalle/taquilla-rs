# Spec Delta

## ADDED Requirements

### Requirement: Formato JSON
Los espectáculos SHALL serializarse a JSON con tipos en minúsculas, importes como enteros de céntimos, identificadores como cadenas UUID, fechas RFC 3339 y aforos con la forma `{"type": ..., "layout": ...}`. Los campos opcionales ausentes MUST tomar su valor por defecto al leer y no escribirse cuando están vacíos.

#### Scenario: Aforo general
- **WHEN** se serializa un aforo general de 500 plazas
- **THEN** el JSON es `{"type":"general","layout":{"capacity":500}}`

#### Scenario: Butacas compactas
- **WHEN** se serializa un aforo con la butaca fila 1, número 2
- **THEN** el JSON es `{"type":"seats","layout":[[1,2]]}`

#### Scenario: Documento antiguo
- **WHEN** se lee un espectáculo sin `description` ni `sessions`
- **THEN** la descripción está vacía, no hay sesiones y al volver a escribirlo no aparece `description`

#### Scenario: Tipo desconocido
- **WHEN** se lee el tipo `opera`
- **THEN** la lectura falla indicando los tipos válidos
