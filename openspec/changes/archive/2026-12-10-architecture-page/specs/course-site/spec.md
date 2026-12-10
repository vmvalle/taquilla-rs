# Spec Delta

## ADDED Requirements

### Requirement: Anexo de arquitectura
El curso SHALL incluir un anexo `arquitectura.md` que describa cada componente de Taquilla, los protocolos entre ellos (REST, gRPC, SSE y eventos de NATS JetStream), qué eventos publica y consume cada servicio, qué tablas usa y qué comparten los servicios en el monorepo. Sus enlaces al código MUST pasar `course-site sync --check`.

#### Scenario: Evento nuevo
- **WHEN** se añade una variante a `DomainEvent`
- **THEN** la tabla de eventos del anexo se actualiza en el mismo cambio

#### Scenario: Navegar desde el inicio
- **WHEN** se abre el índice del curso
- **THEN** la lista de anexos enlaza a «Arquitectura del sistema»
