# Design

## Context

El capítulo 02 dejó `PendingBooking`/`PaidBooking` como un *typestate* de dos estados. Ahora hace falta el ciclo completo y el modelo del catálogo.

## Goals / Non-Goals

**Goals:**
- Que los estados imposibles no se puedan construir (datos por variante, campo `status` privado).
- Una única tabla de transiciones.
- Dominio sin dependencia del reloj del sistema.

**Non-Goals:**
- Serialización (capítulo 06) e identificadores definitivos (capítulo 05).
- Error de dominio unificado (capítulo 04): de momento `InvalidTransition`.

## Decisions

- **`Capacity` como enum con datos** en lugar de un struct con `Option`s. Alternativa descartada: struct con `tipo` + campos opcionales (permite combinaciones absurdas).
- **`InvalidTransition { from: &'static str, to: &'static str }`**: nombres estáticos de `BookingStatus::name()` en lugar de `format!("{:?}")`, para no reservar memoria en cada error.
- **`can_become` como `const fn` con `matches!` sobre la pareja de estados**: la tabla del dominio legible en un solo sitio.
- **`chrono` con `default-features = false, features = ["std"]`**: el dominio recibe `now` como parámetro; sin la característica `clock` ni siquiera puede llamar a `Utc::now()`.
- **`u32::try_from(len).unwrap_or(u32::MAX)`** en lugar de `as u32`: sin truncado silencioso (Clippy `pedantic`).
- **Typestate con trait sellado y estados de tamaño cero**: se ofrece como alternativa didáctica; los servicios usarán el enum porque el estado se leerá de Postgres.

## Risks / Trade-offs

- [Dos modelos de estado pueden confundir] → El capítulo incluye una tabla de cuándo usar cada uno y el módulo `typestate` lo documenta.
