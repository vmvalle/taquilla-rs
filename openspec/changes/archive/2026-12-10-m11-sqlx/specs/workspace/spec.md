# Spec Delta

## MODIFIED Requirements

### Requirement: Calidad comprobada
El repositorio MUST pasar `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y `cargo doc --workspace --no-deps` sin avisos en cada push y en cada pull request. Las consultas de SQLx MUST compilar sin base de datos a partir de `.sqlx/`, y los tests de PostgreSQL MUST ejecutarse contra una base real en CI.

#### Scenario: Aviso de Clippy en un PR
- **WHEN** un cambio introduce un aviso de Clippy
- **THEN** la integración continua falla

#### Scenario: Enlace de documentación roto
- **WHEN** un comentario de documentación enlaza a un tipo que ya no existe
- **THEN** la integración continua falla

#### Scenario: Consulta SQL sin metadatos
- **WHEN** un cambio modifica una consulta de `query!` sin actualizar `.sqlx/`
- **THEN** la integración continua falla
