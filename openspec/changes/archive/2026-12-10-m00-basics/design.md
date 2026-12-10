# Design

## Decisiones

- **Un crate aparte, no el dominio.** Los ejemplos del capítulo 00 son deliberadamente sencillos (contadores con `u32`, precios en céntimos sueltos, un `Venue` de juguete). Meterlos en `taquilla-domain` mezclaría código de práctica con el modelo real que se construye desde el capítulo 03. `taquilla-basics` vive en `crates/basics`, entra solo en el workspace por el *glob* `crates/*` y no tiene dependencias externas.
- **Un módulo por tema.** `variables`, `types`, `functions`, `control_flow`, `text`, `structs`, `enums` y `traits` siguen el orden del capítulo. Así cada enlace del curso apunta a un fichero corto que se lee de una vez.
- **El capítulo es un doctest.** `#[doc = include_str!(...)]` sobre el módulo `chapter` hace que `rustdoc` compile cada bloque `rust` del Markdown. Es el mismo mecanismo de `errores-ownership.md`. Los bloques `rust,run` deben ejecutarse sin fallar y los `rust,compile_fail,EXXXX` deben fallar con ese código.
- **Sin adelantar ownership ni lifetimes.** Las funciones usan `&str`, `&[T]` y `&self`, pero el capítulo solo dice qué significan en una frase y remite al 02 y al 08. Ninguna firma necesita *lifetimes* explícitos.
- **Clippy pedantic también aquí.** El crate hereda los *lints* del workspace. Donde el código idiomático (iteradores, `min`) ocultaría el concepto que se enseña, se elige una forma que Clippy acepte sin excepciones y el capítulo muestra la versión idiomática al lado.
- **Versión 1.1.0.** Un capítulo nuevo es una funcionalidad compatible: `release/1.1.0` lleva el cambio a `master` y la web se vuelve a publicar.
