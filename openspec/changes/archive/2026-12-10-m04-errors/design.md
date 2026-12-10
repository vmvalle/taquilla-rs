# Design

## Context

Las transiciones del capítulo 03 devuelven `InvalidTransition`. No hay aún un error de dominio común.

## Goals / Non-Goals

**Goals:**
- Errores tipados y comparables (`PartialEq`) para poder testear cada variante.
- Mensajes legibles sin mirar el código.
- Ningún `unwrap()` fuera de tests en la biblioteca.

**Non-Goals:**
- Errores de almacenamiento (se añaden en el módulo 12) y traducción a HTTP/gRPC (10 y 13).

## Decisions

- **Las transiciones siguen devolviendo `InvalidTransition`** y `BookingError::InvalidTransition(#[from])` la envuelve. El plan proponía que devolvieran `BookingError`; se prefiere el error más estrecho por función y ensanchar con `From` en la frontera. Quien necesite el error amplio usa `?`.
- **`#[error(transparent)]`** en las variantes que envuelven: reutilizan el mensaje interno sin duplicarlo.
- **`reserve` con `checked_sub(...).ok_or(...)`** en lugar de comparación y resta: misma semántica, imposible restar mal.
- **`ParseLineError` separado de `BookingError`**: parsear texto es otra frontera; `OutOfRange(#[from] BookingError)` reutiliza la validación.
- **Mensajes en inglés**: el código (incluidos los mensajes técnicos) está en inglés por decisión del proyecto; el curso los explica en español.

## Risks / Trade-offs

- [`InsufficientCapacity` con `u32`] → Suficiente para aforos reales; se revisa con `Money` y repositorios en el módulo 05.
