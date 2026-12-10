# Tasks

## 1. Workspace

- [x] 1.1 Crear `Cargo.toml` raíz con `[workspace.dependencies]`, `[workspace.lints]` y perfiles; verificar con `cargo metadata`
- [x] 1.2 Crear `taquilla-domain` con `version()`, doctest y test unitario; verificar con `cargo test -p taquilla-domain`
- [x] 1.3 Crear `taquilla-catalog` que imprima la versión; verificar con `cargo run -p taquilla-catalog`
- [x] 1.4 Añadir `rust-toolchain.toml`, `rustfmt.toml`, `.gitignore` y README raíz; verificar `cargo fmt --check`

## 2. Herramienta del curso

- [x] 2.1 Implementar `course-site sync` con tests de localización de agujas; verificar con `cargo test -p course-site`
- [x] 2.2 Implementar `course-site build` (quiz, compare, mermaid, alertas, vista de código, búsqueda); verificar generando `site-dist/` y abriéndolo en un navegador
- [x] 2.3 Escribir índice del curso, capítulo 01 y glosario con enlaces al código; verificar con `course-site sync --check`

## 3. Automatización

- [x] 3.1 Workflow de CI (fmt, clippy, test, enlaces); verificar que pasa en el PR
- [x] 3.2 Workflow de GitHub Pages; verificar que publica tras el merge en `master`
