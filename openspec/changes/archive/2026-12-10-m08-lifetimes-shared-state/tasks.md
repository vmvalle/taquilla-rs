# Tasks

## 1. Consultas

- [x] 1.1 `FromStr` para `ShowKind`; verificar nombres en mayúsculas y el error
- [x] 1.2 `Query<'a>`, `parse` y `text` con `Cow`; verificar vacío, repetidos, claves desconocidas y que no copia
- [x] 1.3 `TryFrom<Query> for Filter`; verificar la conversión, el tipo inválido y que el filtro sobrevive al texto

## 2. Estado compartido

- [x] 2.1 `SharedCatalog` e `into_shared`; verificar el doctest
- [x] 2.2 Tests de ocho lectores y un escritor, y con `thread::scope`; verificar sin pánicos ni interbloqueos
- [x] 2.3 Ejemplo `lock_contention`; anotar la medida en el capítulo

## 3. Curso

- [x] 3.1 Anexo de errores de lifetimes como doctests; verificar con `cargo test --doc`
- [x] 3.2 Capítulo 08; verificar con `course-site sync --check`
