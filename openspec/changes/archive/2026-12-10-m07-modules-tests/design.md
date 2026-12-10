# Design

## Context

Hasta el módulo 06 todos los módulos del dominio eran públicos y no se exigía documentación.

## Goals / Non-Goals

**Goals:**
- Que reorganizar los ficheros del dominio no rompa a quien lo usa.
- Que la documentación no pueda quedarse obsoleta ni incompleta sin que falle la CI.
- Un test que demuestre que la API pública basta para el caso de uso principal.

**Non-Goals:**
- Publicar el crate en crates.io ni comprobar semver automáticamente.
- Umbrales de cobertura.

## Decisions

- **Fachada mixta**: los tipos transversales (`Money`, ids, `BookingError`, repositorio) en la raíz; los grupos cohesivos (`show`, `catalog`, `booking`, `pricing`) como módulos públicos. `show::Capacity` es más claro que un `Capacity` suelto.
- **`error.rs` conserva las validaciones** (`reserve`, `validate_quantity`, `LineRequest`): el plan pide mover código, no reescribirlo. Al ser privado, renombrarlo después no rompe nada.
- **`missing_docs` como aviso + `-D warnings` en CI** en lugar de `deny` en el código: en local no bloquea mientras se escribe.
- **Cobertura como trabajo separado y no obligatorio**: informa sin frenar los merges.
- **Agujas con rango (`a .. b`)** en `course-site`: algunos fragmentos (las declaraciones de módulos, la tabla de lints) no son un único elemento.

## Risks / Trade-offs

- [Lints nuevos de Clippy en cada versión estable] → La CI usa `stable`; al romperse, se corrige el código en lugar de desactivar el lint (ocurrió con `assert_is_empty` en 1.100).
