# language-basics Specification

## Purpose

Que quien llega desde Java aprenda la sintaxis básica de Rust con ejemplos de taquilla que compilan, se prueban y están enlazados desde el capítulo 00.

## Requirements

### Requirement: Crate de fundamentos
El workspace SHALL incluir el crate `taquilla-basics`, sin dependencias externas, con un módulo por tema del capítulo 00: `variables`, `types`, `functions`, `control_flow`, `text`, `structs`, `enums` y `traits`.

#### Scenario: Ejecutar el recorrido
- **WHEN** se ejecuta `cargo run -p taquilla-basics --example tour`
- **THEN** el programa recorre los temas del capítulo y termina con código de salida 0

#### Scenario: Calidad del crate
- **WHEN** se ejecuta `cargo clippy -p taquilla-basics --all-targets -- -D warnings`
- **THEN** no hay avisos con los *lints* pedantic del workspace

### Requirement: Capítulo verificado
Cada bloque `rust` de `docs/curso/00-fundamentos.md` MUST compilarse en `cargo test`. Los bloques `rust,run` MUST ejecutarse sin pánico y los bloques `rust,compile_fail,EXXXX` MUST fallar con ese código de error.

#### Scenario: Ejemplo que deja de fallar
- **WHEN** un cambio en el lenguaje hace que compile un ejemplo marcado `compile_fail`
- **THEN** `cargo test -p taquilla-basics --doc` falla

### Requirement: Capítulo antes del 01
La web del curso SHALL mostrar el capítulo 00 como primer capítulo del mapa y de la navegación, con el capítulo 01 como siguiente.

#### Scenario: Navegar desde el inicio
- **WHEN** se abre `00-fundamentos.html`
- **THEN** el enlace «Siguiente» lleva a `01-entorno-cargo.html`
