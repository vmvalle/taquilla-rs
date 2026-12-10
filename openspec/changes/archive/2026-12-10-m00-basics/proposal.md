# Proposal

## Why

El curso empieza en el capítulo 01 con Cargo y el workspace, y da por sabida la sintaxis básica de Rust: variables, tipos, funciones, control de flujo y cómo se sustituyen las clases de Java. Quien llega desde Java necesita esa base antes de leer el código de Taquilla. Víctor pidió un módulo 0 que la cubra.

## What Changes

- Capítulo `00 · Fundamentos del lenguaje` en `docs/curso/00-fundamentos.md`, antes del capítulo 01, con puente desde Java, ejemplos ejecutables, ejemplos que no compilan a propósito, cuestionario y autoevaluación.
- Crate de aprendizaje `taquilla-basics` (`crates/basics`), sin dependencias, con un módulo por tema y ejemplos pequeños de taquilla: variables, tipos, funciones, control de flujo, texto, structs, enums y traits.
- Ejemplo `tour` (`cargo run -p taquilla-basics --example tour`) que recorre todos los temas.
- El capítulo se incluye como documentación del crate: cada bloque Rust del Markdown se compila y ejecuta en `cargo test`, y los bloques `compile_fail` deben fallar con su código de error.
- Índice del curso, plan de estudio, glosario y navegación del capítulo 01 actualizados.

## Capabilities

### New Capabilities
- `language-basics`: fundamentos del lenguaje verificados con tests y enlazados desde el capítulo 00.

### Modified Capabilities
- Ninguna.

## Impact

- Nuevo crate `crates/basics`; no lo usa ningún servicio.
- La web gana un capítulo 00 al principio del mapa; el resto de capítulos no cambia.
