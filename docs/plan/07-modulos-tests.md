# 07 · Módulos, tests y calidad

**Fase A · Lenguaje** · Tiempo estimado: 4-5 h · Dificultad para un dev Java: ★☆☆

## Objetivo

Organizar el crate de dominio en módulos con visibilidad deliberada, escribir tests unitarios, de integración y de documentación, y dejar una canalización de CI mínima que haga cumplir formato, lints y pruebas.

## Conexión con Taquilla

Al cerrar este módulo termina la fase de lenguaje: `taquilla-domain` es una biblioteca sin I/O, bien probada y con una API pública pequeña. Los servicios de las fases siguientes se apoyarán en ella, así que conviene fijar su forma ahora.

## Lectura mínima

1. Libro, capítulo 7 (paquetes, crates y módulos), capítulo 11 (tests) y capítulo 14 (más sobre Cargo).
2. Rustlings: `modules`, `tests`, `clippy`.
3. [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/): lee la lista de comprobación y aplica los apartados de nombres e interoperabilidad.
4. Effective Rust, ítems 22 y 27 (minimizar visibilidad, documentar interfaces públicas), 29 y 30 (Clippy y más tipos de tests).

## Puente desde Java

| Java | Rust |
|------|------|
| Paquetes | Módulos (`mod`), con árbol de ficheros equivalente |
| `public` / `protected` / package-private / `private` | `pub` / — / `pub(crate)` / privado por defecto |
| Por defecto visible dentro del paquete | **Todo es privado por defecto** |
| JUnit | Tests integrados: `#[test]` y `cargo test` |
| Pruebas en `src/test/java` | Unitarias junto al código (`#[cfg(test)]`), de integración en `tests/` |
| Mockito | Traits y dobles de prueba escritos a mano; `mockall` si hace falta |
| JaCoCo | `cargo llvm-cov` |
| Ejemplos en Javadoc | *Doctests*: el código en la documentación se ejecuta como test |

## Concepto → Taquilla

Estructura de `crates/domain`:

```
crates/domain/
├── Cargo.toml
├── src/
│   ├── lib.rs
│   ├── ids.rs           # SesionId, ReservaId, EspectaculoId
│   ├── dinero.rs        # Dinero
│   ├── espectaculo.rs   # Espectaculo, TipoEspectaculo, Aforo
│   ├── precio.rs        # PoliticaPrecio y sus implementaciones
│   ├── reserva.rs       # Reserva, EstadoReserva, transiciones
│   ├── catalogo.rs      # Catalogo, Filtro, búsqueda
│   ├── consulta.rs      # parser de consultas (módulo 08)
│   └── error.rs         # ReservaError
├── tests/
│   └── flujo_reserva.rs # integración: crear, pagar, emitir
└── examples/
    └── demo_dominio.rs
```

`lib.rs` decide qué forma parte de la API pública:

```rust
//! Dominio de Taquilla: tipos y reglas puras, sin I/O.

mod dinero;
mod error;
mod ids;
mod precio;

pub mod catalogo;
pub mod espectaculo;
pub mod reserva;

pub use dinero::Dinero;
pub use error::ReservaError;
pub use ids::{EspectaculoId, ReservaId, SesionId};
pub use precio::{PoliticaPrecio, PrecioAbono, PrecioDinamico, PrecioFijo};
```

Regla: lo que no esté en `pub` o `pub use` no se puede romper desde fuera. Empieza privado y abre solo lo necesario. Para uso entre módulos del mismo crate, `pub(crate)`.

Test unitario junto al código y doctest:

```rust
/// Devuelve el aforo restante tras reservar.
///
/// ```
/// use taquilla_domain::reserva::reservar;
/// assert_eq!(reservar(10, 3), Ok(7));
/// ```
pub fn reservar(disponibles: u32, pedidas: u32) -> Result<u32, ReservaError> { /* ... */ }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechaza_mas_de_lo_disponible() {
        assert!(matches!(
            reservar(2, 5),
            Err(ReservaError::AforoInsuficiente { pedidas: 5, disponibles: 2 })
        ));
    }
}
```

Test de propiedades opcional con `proptest`: «para cualquier aforo y cantidad válidos, reservar nunca devuelve un aforo negativo ni mayor que el inicial».

CI mínimo en `.github/workflows/ci.yml`:

```yaml
name: ci
on: [push, pull_request]
jobs:
  verificar:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
      - run: cargo fmt --all --check
      - run: cargo clippy --workspace --all-targets -- -D warnings
      - run: cargo test --workspace
```

## Entregable

1. Reorganiza `taquilla-domain` según la estructura anterior. Mueve código, no lo reescribas.
2. Reduce la API pública al mínimo razonable. Comprueba con `cargo doc --open` qué ve alguien que usa tu crate.
3. Cada tipo y función pública lleva comentario de documentación (`///`); al menos tres con doctest.
4. Un test de integración en `tests/flujo_reserva.rs` que recorra: crear sesión, calcular precio, reservar, pagar y emitir.
5. Añade el workflow de CI y verifica que pasa en tu repositorio.
6. `cargo clippy --workspace --all-targets -- -D warnings` sin avisos. Si desactivas un lint, justifícalo con un comentario.
7. `git tag m07`.

## Autoevaluación

- [ ] Sabes qué diferencia hay entre `mod`, `use` y `pub use`.
- [ ] Puedes explicar por qué `tests/` solo ve la API pública y los tests dentro de `src/` ven todo.
- [ ] Cuando cambias una firma pública, sabes cómo lo descubrirías antes de publicar.
- [ ] Tus tests no dependen del orden ni del reloj real.
- [ ] El CI falla si alguien deja un aviso de Clippy.

## Trampas habituales

- Hacer todo `pub` «para que compile».
- `use modulo::*` generalizado: dificulta saber de dónde viene cada nombre.
- Tests que dependen de `Utc::now()`: inyecta el instante como parámetro.
- Desactivar Clippy en lugar de entender el consejo.

---

Anterior: [06 · Colecciones, iteradores y serde](06-colecciones-iteradores.md) · [Índice](README.md) · Siguiente: [08 · Lifetimes y smart pointers](08-lifetimes-smart-pointers.md)
