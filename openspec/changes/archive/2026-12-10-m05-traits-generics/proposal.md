# Proposal

## Why

Los importes son enteros sueltos (`u64` de céntimos) y los identificadores, números que se pueden confundir entre sí. Además, cada tipo de espectáculo necesita su propia forma de calcular el precio, y el catálogo necesitará un almacenamiento intercambiable (memoria hoy, Postgres en el módulo 11). Es el momento de enseñar traits, genéricos, `dyn Trait`, newtypes y las conversiones estándar.

## What Changes

- `Money`: céntimos en `i64` privado, aritmética comprobada, `Add`, `Sum`, `Display` y porcentajes en puntos básicos.
- Identificadores `ShowId`, `SessionId` y `BookingId` sobre `Uuid`, generados por una macro `id_type!` con `From`, `FromStr` y `Display`.
- Trait `PricingPolicy` con método por defecto y tres implementaciones (`FixedPrice`, `DynamicPrice`, `SeasonPassPrice`); `total` genérica y `Policies` con `Box<dyn PricingPolicy + Send + Sync>`.
- Trait `ShowRepository`, `InMemoryShowRepository` y `publish` genérica con validación.
- `BookingLine` y `PaidBooking` usan `Money`; `pay` devuelve `Result` y detecta desbordamientos. **BREAKING** para el código de los capítulos 02 y 03, que se actualiza.
- `BookingError` gana `NoPricingPolicy` y `AmountOverflow`.
- Capítulo 05 del curso y notas de evolución en el 02.

## Capabilities

### New Capabilities
- `pricing`: cálculo del precio de las entradas según el tipo de espectáculo.
- `show-repository`: alta y consulta de espectáculos detrás de un trait.

### Modified Capabilities
- `booking-totals`: el total usa `Money`, detecta desbordamientos y el identificador es un UUID.

## Impact

- Dependencias: `uuid` en `taquilla-domain` (sin generación aleatoria: los ids se crean fuera del dominio); `proptest` como dependencia de desarrollo.
