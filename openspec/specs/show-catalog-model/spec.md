# show-catalog-model Specification

## Purpose

Describir lo que Taquilla vende: espectáculos de tres tipos y sesiones con un aforo general, por zonas o por butacas numeradas.

## Requirements

### Requirement: Tipos de espectáculo
El sistema SHALL distinguir tres tipos de espectáculo: concierto, deportivo y cine.

#### Scenario: Tipo conocido
- **WHEN** se crea un espectáculo
- **THEN** su tipo es exactamente uno de concierto, deportivo o cine

### Requirement: Aforo de una sesión
El aforo total de una sesión SHALL calcularse según su organización: el valor declarado si es general, la suma de zonas si es por zonas y el número de butacas si es numerado.

#### Scenario: Concierto por zonas
- **WHEN** una sesión tiene zonas de 800 y 1 200 plazas
- **THEN** su aforo total es 2 000

#### Scenario: Cine con butacas
- **WHEN** una sala tiene 10 filas de 12 butacas
- **THEN** su aforo total es 120

#### Scenario: Zona inexistente
- **WHEN** se busca una zona que no existe o el aforo no es por zonas
- **THEN** el resultado indica ausencia, sin error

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
