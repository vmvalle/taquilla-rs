# Tasks

## 1. Catálogo

- [x] 1.1 Tipos `ShowKind`, `Zone`, `Seat`, `Capacity`, `Show`, `Session` con `chrono` sin reloj; verificar con `cargo test -p taquilla-domain show`
- [x] 1.2 `Capacity::total` y `Capacity::zone` con tests por variante

## 2. Ciclo de vida

- [x] 2.1 `BookingStatus`, `Booking` y transiciones con `InvalidTransition`; verificar con el test de la tabla completa (25 celdas)
- [x] 2.2 Typestate `TypedBooking<S>` con doctest `compile_fail,E0599`

## 3. Curso

- [x] 3.1 Ejemplo `domain_demo`; verificar con `cargo run -p taquilla-domain --example domain_demo`
- [x] 3.2 Capítulo 03 con enlaces; verificar con `course-site sync --check`
