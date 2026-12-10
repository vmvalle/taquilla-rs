# Design

## Context

`taquilla-domain` solo expone `version()`. Los identificadores siguen siendo enteros (`BookingId(u64)`); el capítulo 05 los cambiará por *newtypes* de `Uuid` y los céntimos por `Money`.

## Goals / Non-Goals

**Goals:**
- Que la API del dominio no obligue a clonar: parámetros prestados (`&[T]`, `&str`).
- Que el compilador impida pagar dos veces una reserva.
- Que los errores del *borrow checker* que se enseñan estén verificados por `cargo test`.

**Non-Goals:**
- Aritmética de dinero segura frente a desbordamiento (capítulo 05).
- Estados de reserva completos (capítulo 03).

## Decisions

- **`&[BookingLine]` en lugar de `&Vec<BookingLine>`**: más general (arrays, subrangos) y mismo coste.
- **`pay(self)` por valor**: la transición mueve el `Vec` de líneas al nuevo struct, reutilizando su buffer; un test compara punteros para demostrarlo. Alternativa descartada: un campo `paid: bool` comprobado en ejecución.
- **`normalize_code` devuelve `String`**: el resultado es texto nuevo. Se valoró `Cow<str>` para no reservar si ya está normalizado; se deja para el capítulo 08, donde se explican los *lifetimes*.
- **Anexo incluido con `#[doc = include_str!(...)]`**: los bloques `compile_fail,E0xxx` del Markdown se compilan como doctests. Así el curso y el compilador no pueden discrepar.

## Risks / Trade-offs

- [`u64` puede desbordar al multiplicar] → Documentado en el capítulo; se resuelve en el 05 con `Money::checked_mul`.
- [Un cambio de `rustc` podría alterar el código de error esperado] → El doctest fallaría y obligaría a actualizar el anexo.
