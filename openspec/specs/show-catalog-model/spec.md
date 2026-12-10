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
