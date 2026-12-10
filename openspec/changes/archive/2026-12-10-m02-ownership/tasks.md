# Tasks

## 1. Dominio

- [x] 1.1 `BookingLine` y `total_cents` con tests (varias líneas, vacío, subrango); verificar con `cargo test -p taquilla-domain`
- [x] 1.2 `PendingBooking::pay(self)` con test de identificador y de reutilización del buffer, y doctest `compile_fail,E0382`
- [x] 1.3 `normalize_code` y `first_word` con tests y la explicación de la elisión de *lifetimes* en su documentación

## 2. Curso

- [x] 2.1 Anexo de errores de ownership incluido como doctest; verificar que `cargo test` compila los ejemplos que fallan
- [x] 2.2 Capítulo 02 con enlaces al código; verificar con `course-site sync --check`
