# 01 · Entorno, Cargo y workspace

**Fase A · Lenguaje** · Tiempo estimado: 3-4 h · Dificultad para un dev Java: ★☆☆

## Objetivo

Tener el toolchain instalado, entender qué hace Cargo y dejar creado el esqueleto de Taquilla como *workspace* de varios crates.

## Conexión con Taquilla

Taquilla tendrá una librería de dominio compartida y seis servicios. En Java sería un proyecto Maven multimódulo; en Rust es un **workspace**: varios crates con un único `Cargo.lock` y una única carpeta `target/`. Lo creas ahora para no reorganizar después.

## Lectura mínima

1. Libro, capítulos 1 y 2 (instalación, Hello World, Cargo, juego de adivinar).
2. Cargo Book: *Workspaces* y *Specifying Dependencies*.
3. Rustlings: `intro`, `variables`, `functions`, `if`. Detalles en [00-recursos](00-recursos.md).

## Puente desde Java

| Java | Rust |
|------|------|
| Maven / Gradle | Cargo (build, dependencias, tests y docs en una sola herramienta) |
| `pom.xml` | `Cargo.toml` |
| Proyecto multimódulo | Workspace |
| Maven Central | crates.io (y docs.rs para la documentación) |
| `mvn test` | `cargo test` |
| Checkstyle / google-java-format | `cargo clippy` / `cargo fmt` |
| Javadoc | `cargo doc --open` |
| `final` por defecto no existe | Variables **inmutables por defecto**; `let mut` para mutar |
| JVM, bytecode | Binario nativo por plataforma; sin runtime |

## Concepto → Taquilla

Estructura inicial:

```
taquilla/
├── Cargo.toml
├── crates/
│   └── domain/          # librería: src/lib.rs
└── services/
    └── catalog/         # binario: src/main.rs
```

`Cargo.toml` raíz:

```toml
[workspace]
resolver = "3"
members = ["crates/*", "services/*"]

[workspace.package]
edition = "2024"
version = "0.1.0"

[workspace.dependencies]
# Versiones centralizadas: cada crate las usa con `dep.workspace = true`
```

`crates/domain/Cargo.toml`:

```toml
[package]
name = "taquilla-domain"
version.workspace = true
edition.workspace = true
```

`services/catalog/Cargo.toml` depende de la librería por ruta:

```toml
[package]
name = "taquilla-catalog"
version.workspace = true
edition.workspace = true

[dependencies]
taquilla-domain = { path = "../../crates/domain" }
```

Comandos que usarás a diario: `cargo check` (comprueba sin generar binario, muy rápido), `cargo build`, `cargo run -p taquilla-catalog`, `cargo test`, `cargo fmt`, `cargo clippy`.

## Entregable

1. Instala Rust con `rustup` y actualiza con `rustup update`.
2. Crea el workspace anterior y un repositorio git con `.gitignore` que excluya `target/`.
3. `taquilla-domain` expone una función `pub fn version() -> &'static str` que devuelve `"taquilla 0.1"`.
4. `taquilla-catalog` la llama desde `main` e imprime el resultado.
5. Configura el editor (rust-analyzer) y comprueba que ves tipos inferidos al pasar el ratón.
6. Añade un `README.md` corto en la raíz con los comandos de arranque.
7. `git tag m01`.

## Autoevaluación

- [ ] `cargo run -p taquilla-catalog` imprime el texto esperado.
- [ ] `cargo fmt --check` y `cargo clippy -- -D warnings` pasan sin avisos.
- [ ] Sabes explicar la diferencia entre `cargo check` y `cargo build`.
- [ ] Sabes por qué `Cargo.lock` se versiona en binarios y qué pasa si se ignora.
- [ ] Sabes qué es una *edición* (2024) y que no rompe compatibilidad entre crates de distintas ediciones.

## Trampas habituales

- Esperar un «compilar y listo» como en Java: la primera compilación de dependencias es lenta, las siguientes son incrementales.
- Olvidar `target/` en `.gitignore`: pesa gigas.
- Mezclar versiones de dependencias entre crates del mismo workspace: usa `[workspace.dependencies]`.
- Usar `cargo build` en cada cambio: `cargo check` ahorra mucho tiempo.

---

Anterior: — · [Índice](README.md) · Siguiente: [02 · Ownership y borrowing](02-ownership-borrowing.md)
