# workspace Specification

## Purpose

Definir cómo se construye, verifica y ejecuta el repositorio de Taquilla como un único workspace de Cargo con calidad comprobada automáticamente.

## Requirements

### Requirement: Workspace único
El repositorio SHALL ser un workspace de Cargo con edición 2024, un único `Cargo.lock` versionado y todas las versiones de dependencias declaradas en la raíz.

#### Scenario: Compilar todo el repositorio
- **WHEN** se ejecuta `cargo build --workspace` en un clon limpio
- **THEN** compilan todos los crates de `crates/`, `services/` y `tools/` sin errores

#### Scenario: Nuevo crate sin tocar la raíz
- **WHEN** se crea un crate nuevo dentro de `services/`
- **THEN** forma parte del workspace sin modificar la lista de miembros

### Requirement: Versión visible
El binario del catálogo SHALL imprimir la versión de la plataforma obtenida de la biblioteca de dominio.

#### Scenario: Ejecutar el catálogo
- **WHEN** se ejecuta `cargo run -p taquilla-catalog`
- **THEN** la salida estándar contiene exactamente `taquilla 0.1`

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
