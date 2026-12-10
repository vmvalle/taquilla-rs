# Tasks

## 1. Código

- [x] 1.1 Crear `taquilla-basics` con los módulos `variables`, `types`, `functions`, `control_flow`, `text`, `structs`, `enums` y `traits`, con doctests y tests unitarios; verificar con `cargo test -p taquilla-basics`
- [x] 1.2 Añadir el ejemplo `tour`; verificar con `cargo run -p taquilla-basics --example tour`

## 2. Curso

- [x] 2.1 Escribir `docs/curso/00-fundamentos.md` con enlaces al código; verificar con `course-site sync --check`
- [x] 2.2 Incluir el capítulo como documentación del crate; verificar que `cargo test -p taquilla-basics --doc` compila sus bloques y que los `compile_fail` fallan
- [x] 2.3 Actualizar índice, plan, glosario y navegación del capítulo 01; verificar con `course-site build`

## 3. Entrega

- [x] 3.1 Pasar fmt, Clippy pedantic, tests, `cargo doc` y `cargo deny`; PR a `develop` con CI en verde
- [x] 3.2 Publicar `release/1.1.0` en `master` y comprobar el despliegue de Pages
