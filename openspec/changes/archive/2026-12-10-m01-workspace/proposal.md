# Proposal

## Why

Taquilla es un curso práctico de Rust para desarrolladores Java. Antes de escribir dominio o servicios hace falta un esqueleto que compile, una forma reproducible de construirlo y la infraestructura del propio curso: documentación en Markdown enlazada al código exacto y una web interactiva publicada en GitHub Pages.

## What Changes

- Workspace de Cargo (edición 2024, resolver 3) con dependencias, lints y perfiles centralizados.
- Crate de biblioteca `taquilla-domain` con `version()` y binario `taquilla-catalog` que la imprime.
- `rust-toolchain.toml`, `rustfmt.toml`, `.gitignore` y README raíz con los comandos de arranque.
- Herramienta `course-site` (Rust) que mantiene sincronizados los enlaces del curso al código (`sync`, `sync --check`) y genera la web (`build`).
- Capítulo 01 del curso, índice, glosario y el plan de estudio original en `docs/plan/`.
- CI mínimo (formato, Clippy, tests, enlaces del curso) y despliegue de la web en GitHub Pages.
- OpenSpec inicializado para gestionar un cambio por módulo.

## Capabilities

### New Capabilities
- `workspace`: cómo se construye, se verifica y se ejecuta el repositorio.
- `course-site`: enlaces verificados entre el curso y el código, y la web interactiva del curso.

### Modified Capabilities
- Ninguna.

## Impact

- Nuevos ficheros raíz (`Cargo.toml`, `Cargo.lock`, configuración de toolchain y formato).
- Nuevos crates: `crates/domain`, `services/catalog`, `tools/course-site`.
- Nuevos workflows en `.github/workflows/`. Requiere activar GitHub Pages con origen «GitHub Actions».
