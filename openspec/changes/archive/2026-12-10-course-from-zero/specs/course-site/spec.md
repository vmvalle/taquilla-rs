# Spec Delta

## ADDED Requirements

### Requirement: Conceptos presentados antes de usarse
Cada capítulo del curso SHALL presentar, antes de entrar en el código del proyecto, los conceptos de Rust y las tecnologías que usa por primera vez: qué son, qué problema resuelven y a qué se parecen en Java, con al menos un diagrama o una tabla.

#### Scenario: Lector que no conoce la tecnología
- **WHEN** alguien que sabe Java y no ha usado Tokio, Axum, SQLx, gRPC ni NATS abre el capítulo que los introduce
- **THEN** encuentra tras el «Puente desde Java» una sección que explica qué es cada uno y una tabla de vocabulario del capítulo

#### Scenario: Diagramas que se dibujan
- **WHEN** se añade o cambia un bloque `mermaid`
- **THEN** se comprueba que la biblioteca Mermaid lo dibuja sin error antes de publicarlo

### Requirement: Mapa de tecnologías
El curso SHALL incluir un anexo `tecnologias.md` que liste cada biblioteca y herramienta del proyecto con qué es, para qué la usa Taquilla, su equivalente en Java y el capítulo que la introduce.

#### Scenario: Dependencia nueva
- **WHEN** se añade una dependencia al workspace que el curso menciona
- **THEN** el anexo gana su fila en el mismo cambio
