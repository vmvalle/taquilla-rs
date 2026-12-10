# Tasks

## 1. API pública

- [x] 1.1 Módulos privados y reexportaciones en `lib.rs`; actualizar ejemplos y doctests; verificar con `cargo doc`
- [x] 1.2 `#![warn(missing_docs)]` y documentar campos y variantes; verificar cero avisos
- [x] 1.3 `search_key` como `pub(crate)` en `text`; verificar sus tests

## 2. Tests y CI

- [x] 2.1 `tests/booking_flow.rs` con la compra completa, la caducidad y los límites; verificar con `cargo test --test booking_flow`
- [x] 2.2 Paso `cargo doc` con `-D warnings` y trabajo de cobertura en `ci.yml`; verificar en el PR

## 3. Curso

- [x] 3.1 Agujas con rango en `course-site`; verificar con tests propios
- [x] 3.2 Capítulo 07; verificar con `course-site sync --check`
