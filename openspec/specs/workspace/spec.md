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
El repositorio MUST pasar `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` en cada push y en cada pull request.

#### Scenario: Aviso de Clippy en un PR
- **WHEN** un cambio introduce un aviso de Clippy
- **THEN** la integración continua falla
