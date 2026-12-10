# Proposal

## Why

Termina la fase de lenguaje. Los servicios de las fases siguientes dependerán de `taquilla-domain`, así que conviene fijar ahora una API pública pequeña, documentada y probada como la usaría un cliente, y que la CI lo haga cumplir.

## What Changes

- `lib.rs` como fachada: `error`, `ids`, `money` y `repository` pasan a ser privados y sus tipos se reexportan en la raíz. **BREAKING** para rutas como `taquilla_domain::money::Money` (ahora `taquilla_domain::Money`).
- `#![warn(missing_docs)]` y documentación de todos los campos y variantes públicos.
- `search_key` se mueve a `text` como `pub(crate)`.
- Test de integración `tests/booking_flow.rs` que recorre la compra completa con la API pública.
- CI: comprobación de `cargo doc` con `-D warnings` y trabajo informativo de cobertura con `cargo llvm-cov`.
- `course-site`: rangos entre dos agujas (`a .. b`) y bloques de documentación completos.
- Capítulo 07 del curso.

## Capabilities

### New Capabilities
- `domain-api`: forma y documentación de la API pública de `taquilla-domain`.

### Modified Capabilities
- `workspace`: la calidad comprobada incluye la documentación.

## Impact

- Código que importaba los módulos ahora privados (ejemplos y doctests del propio crate, actualizados).
