# Tasks

## 1. Errores de dominio

- [x] 1.1 `BookingError` con `thiserror`, `validate_quantity` y `reserve`; verificar un test por variante
- [x] 1.2 `InvalidTransition` como error y conversión con `#[from]`; verificar el test de `?`
- [x] 1.3 `LineRequest: FromStr` y `ParseLineError`; verificar los cuatro errores y la cadena `source()`

## 2. Binario y curso

- [x] 2.1 Ejemplo `load_catalog` con `anyhow`; verificar la salida con fichero inexistente y JSON roto
- [x] 2.2 Capítulo 04 con enlaces; verificar con `course-site sync --check`
