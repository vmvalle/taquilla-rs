# show-repository Specification

## Purpose

Guardar y consultar espectáculos a través de una abstracción que permita cambiar el almacenamiento sin tocar la lógica.

## Requirements

### Requirement: Publicar un espectáculo
Publicar SHALL guardar el espectáculo con su identificador y MUST rechazar títulos o ciudades vacíos y los identificadores ya usados, sin modificar el repositorio.

#### Scenario: Publicación válida
- **WHEN** se publica un concierto con título y ciudad
- **THEN** se puede encontrar por su identificador

#### Scenario: Título vacío
- **WHEN** el título solo contiene espacios
- **THEN** la publicación falla con «título vacío» y el repositorio sigue vacío

#### Scenario: Identificador repetido
- **WHEN** se publica dos veces con el mismo identificador
- **THEN** la segunda falla con «ya existe» y se conserva el primero

### Requirement: Consulta sin copia
Buscar un espectáculo SHALL devolver una referencia al guardado, o nada si el identificador no existe.

#### Scenario: Identificador desconocido
- **WHEN** se busca un identificador no publicado
- **THEN** el resultado está vacío
