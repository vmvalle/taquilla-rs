# Design

## Context

Tras el módulo 04 hay errores tipados, pero el dinero es `u64` y `BookingId` envuelve un `u64`. No hay abstracciones para precios ni almacenamiento.

## Goals / Non-Goals

**Goals:**
- Que el compilador impida mezclar identificadores y operar dinero con flotantes.
- Mostrar el mismo trait usado con despacho estático y dinámico.
- Sin coste en ejecución por los newtypes (comprobado con `size_of`).

**Non-Goals:**
- Varias monedas, impuestos o redondeos fiscales.
- Repositorios asíncronos o persistentes (módulos 09 y 11).

## Decisions

- **`i64` de céntimos y no `u64`**: los reembolsos y descuentos necesitan restas que pueden quedar negativas durante el cálculo. 9,2 × 10¹⁶ € de margen es suficiente.
- **Sin `Mul`, `Sub` ni `Div` como operadores**: solo `checked_mul`/`checked_add` explícitos para datos externos y `Add` (con pánico) para sumas internas. Desbordar es un bug, no un caso de negocio.
- **Puntos básicos (`u32`, 10 000 = 100 %)** con intermedio `i128` y redondeo a la mitad lejos del cero: exacto y sin flotantes.
- **`PriceRequest` en lugar de `(base, occupancy)`**: el plan original no permitía el descuento por abono, que depende del número de sesiones.
- **`?Sized` en `total`**: una sola función sirve para `&DynamicPrice` y `&dyn PricingPolicy`.
- **Macro `id_type!`** en lugar de un `Id<T>` con `PhantomData`: mensajes de error y documentación más claros para quien aprende; el genérico fantasma se menciona como alternativa.
- **`ShowRepository` síncrono y con `&mut self`**: el estado compartido entre hilos llega en el módulo 08.

## Risks / Trade-offs

- [`Add` con pánico] → Documentado; las entradas externas usan las variantes `checked_*`.
- [Cambio de `pay` a `Result`] → Se actualizan los capítulos 02 y 03 con notas «Así evolucionó».
