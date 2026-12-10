# Tasks

## 1. Tipos con significado

- [x] 1.1 `Money` con aritmética comprobada, `Add`, `Sum`, `Display` y `percent_bp`; verificar tests de redondeo y desbordamiento
- [x] 1.2 Macro `id_type!` y `ShowId`/`SessionId`/`BookingId`; verificar tamaño igual a `Uuid` e ida y vuelta por texto
- [x] 1.3 Migrar `BookingLine`, `total` y `pay` a `Money`; verificar el test de desbordamiento y los doctests

## 2. Traits

- [x] 2.1 `PricingPolicy` y sus tres implementaciones; verificar la tabla de precios y los tests de propiedades
- [x] 2.2 `total` genérica, `Policies` y `calculate_total`; verificar que genérico y `dyn` dan el mismo resultado
- [x] 2.3 `ShowRepository`, `InMemoryShowRepository` y `publish`; verificar las validaciones

## 3. Curso

- [x] 3.1 Capítulo 05 y notas de evolución en el 02; verificar con `course-site sync --check`
