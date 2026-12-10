# 07 · Módulos, tests y documentación

<!-- course: phase="A · Lenguaje" hours="4-5" summary="Módulos y visibilidad, una API pública pequeña, documentación obligatoria, los tres tipos de test y una CI que lo hace cumplir." -->

**Rama:** `feature/m07-modules-tests` · **OpenSpec:** [`m07-modules-tests`](../../openspec/changes/archive/2026-12-10-m07-modules-tests/proposal.md) · **Plan original:** [módulo 07](../plan/07-modulos-tests.md)

## Qué vas a aprender

- Cómo se organiza un crate en módulos y qué significan `mod`, `use` y `pub use`.
- Los niveles de visibilidad: privado, `pub(crate)`, `pub(super)` y `pub`.
- Diseñar una API pública pequeña con una **fachada** de reexportaciones.
- Documentar con `///` y `//!`, enlaces entre tipos y *doctests*.
- Los tres tipos de test de Rust y qué puede ver cada uno.
- Hacer cumplir todo lo anterior en la CI.

Con este capítulo termina la fase de lenguaje: `taquilla-domain` es una biblioteca sin I/O, probada y documentada, sobre la que se construirán los servicios.

## Puente desde Java

| Java | Rust |
|------|------|
| Paquete | Módulo (`mod`), normalmente un fichero |
| `import` | `use` |
| Clase `public` en un paquete interno | `pub use`: reexportar desde otro sitio |
| `public` / package-private / `private` | `pub` / `pub(crate)` / privado (por defecto) |
| **Por defecto, visible en el paquete** | **Por defecto, privado** |
| JUnit en `src/test/java` | `#[test]` junto al código y en `tests/` |
| Ejemplos de Javadoc (no se ejecutan) | *Doctests*: se compilan y ejecutan con `cargo test` |
| Checkstyle, SpotBugs | `rustfmt`, Clippy |
| JaCoCo | `cargo llvm-cov` |
| japicmp | `cargo semver-checks` |

## Qué problema resuelve cada pieza

Hasta aquí el dominio ha crecido fichero a fichero. Este capítulo lo convierte en una **biblioteca**: algo que otros crates (los servicios) usarán sin conocer su interior. Para eso hacen falta cuatro cosas, y Rust trae una herramienta para cada una:

| Necesidad | Herramienta | Qué garantiza |
|-----------|-------------|---------------|
| Decidir qué se ve desde fuera | Módulos y visibilidad (`mod`, `pub`) | Lo privado se puede cambiar sin romper a nadie |
| Explicar cómo se usa | Documentación (`///`) | Los ejemplos se compilan: no pueden quedar obsoletos |
| Comprobar que funciona | Tests unitarios, de integración y *doctests* | Cada tipo de test ve una parte distinta del crate |
| Que nadie se salte lo anterior | Integración continua (CI) | Cada cambio pasa las mismas comprobaciones antes de mezclarse |

**CI** (*continuous integration*) es un servicio que ejecuta unos comandos en una máquina limpia cada vez que alguien sube código. En este repositorio lo hace GitHub Actions, y lo que ejecuta está descrito en un fichero YAML del propio repositorio.

Una diferencia con Java que conviene tener presente: en Java el paquete lo determina la carpeta y el compilador recoge todos los ficheros que encuentra. En Rust **un fichero no forma parte del crate hasta que alguien lo declara** con `mod nombre;`. Si creas `money.rs` y no escribes `mod money;` en `lib.rs`, ese fichero no se compila.

```mermaid
flowchart LR
    user["Un servicio<br/>(otro crate)"]
    subgraph crate ["crate taquilla_domain · lib.rs decide qué se ve"]
        direction TB
        facade(["pub use money::Money<br/>reexportado en la raíz"])
        show["pub mod show<br/>Show, Capacity, Seat"]
        money["mod money (privado)<br/>struct Money"]
        facade --- money
    end
    user -->|"taquilla_domain::Money"| facade
    user -->|"taquilla_domain::show::Capacity"| show
    user -. "taquilla_domain::money::Money<br/>no compila" .-x money
```

## Módulos

Un crate es un árbol de módulos cuya raíz es `lib.rs` (o `main.rs`). Cada `mod x;` busca el fichero `x.rs` (o `x/mod.rs`) y lo cuelga del árbol. El de Taquilla es plano:

```text
crates/domain/
├── src/
│   ├── lib.rs          raíz: declara módulos y reexporta la API
│   ├── booking.rs      reservas, líneas y ciclo de vida
│   ├── catalog.rs      catálogo, filtros y paginación
│   ├── error.rs        BookingError y validaciones
│   ├── ids.rs          ShowId, SessionId, BookingId
│   ├── money.rs        Money
│   ├── pricing.rs      PricingPolicy y sus implementaciones
│   ├── repository.rs   ShowRepository
│   ├── show.rs         Show, Session, Capacity
│   ├── text.rs         utilidades de texto
│   └── typestate.rs    la reserva como máquina de estados en tipos
├── tests/
│   └── booking_flow.rs test de integración
└── examples/           domain_demo, load_catalog, search_catalog
```

Tres palabras clave que conviene no confundir:

- **`mod money;`** declara que el módulo existe (y dónde está su código). Solo se escribe una vez, en el módulo padre.
- **`use crate::money::Money;`** crea un atajo para no escribir la ruta completa. No cambia qué es visible.
- **`pub use money::Money;`** reexporta: hace que `Money` también sea accesible como `taquilla_domain::Money`, aunque el módulo `money` sea privado.

## Visibilidad: todo empieza privado

En Java, una clase sin modificador es visible en todo su paquete. En Rust, **todo es privado** salvo que digas lo contrario, y la privacidad se aplica por módulo:

| Modificador | Visible desde |
|-------------|---------------|
| (ninguno) | El módulo actual y sus hijos |
| `pub(super)` | El módulo padre |
| `pub(crate)` | Todo el crate, nunca desde fuera |
| `pub` | Cualquiera que pueda llegar al módulo |

```rust,compile_fail
mod money {
    pub struct Money {
        cents: i64, // campo privado
    }
    impl Money {
        pub fn from_cents(cents: i64) -> Self { Self { cents } }
    }
}

fn main() {
    let m = money::Money::from_cents(100);
    println!("{}", m.cents); // error[E0616]: field `cents` of struct `Money` is private
}
```

Los campos privados son la herramienta más potente: [`Money`](../../crates/domain/src/money.rs#L10-L24 "pub struct Money") solo se construye con sus constructores, y el estado de [`Booking`](../../crates/domain/src/booking.rs#L189-L200 "pub struct Booking {") solo cambia con sus transiciones. Ningún código externo puede dejarlos en un estado inválido.

Ejemplos de cada nivel en Taquilla:

- **Privado:** [`SearchKey`](../../crates/domain/src/catalog.rs#L69-L75 "struct SearchKey") es un detalle de implementación del catálogo.
- **`pub(crate)`:** [`search_key`](../../crates/domain/src/text.rs#L43-L50 "pub(crate) fn search_key") la usa el catálogo, pero no forma parte de la API: puede cambiar sin romper a nadie fuera del crate.
- **`pub` en un módulo privado:** el *trait* [`Sealed`](../../crates/domain/src/typestate.rs#L27-L30 "mod sealed") es `pub` para poder usarlo como supertrait, pero vive en un módulo privado. Nadie fuera puede nombrarlo, así que nadie puede añadir estados nuevos a la reserva. Es el patrón *sealed trait*, el equivalente a `sealed interface` de Java 17.

> [!IMPORTANT]
> **La privacidad es por módulo, no por tipo.** En Java, `private` protege un miembro del resto de clases, incluso del mismo fichero. En Rust, cualquier código del mismo módulo (y de sus hijos, como `mod tests`) ve los campos privados. Por eso los tests unitarios pueden comprobar el estado interno sin *getters* artificiales ni reflexión.

## Una API pública pequeña: la fachada

[`lib.rs`](../../crates/domain/src/lib.rs#L23-L45 "// Private modules .. pub use repository::") decide qué ve quien usa el crate:

```rust
mod error;      // privados: solo se ve lo que se reexporta
mod ids;
mod money;
mod repository;

pub mod booking;   // públicos: grupos de tipos que se usan por su ruta
pub mod catalog;
pub mod pricing;
pub mod show;
pub mod text;
pub mod typestate;

pub use error::{BookingError, LineRequest, MAX_TICKETS_PER_BOOKING, ParseLineError, reserve, validate_quantity};
pub use ids::{BookingId, SessionId, ShowId};
pub use money::Money;
pub use repository::{InMemoryShowRepository, PublishError, ShowRepository, publish};
```

El criterio: los tipos que usa todo el mundo (`Money`, los ids, el error de dominio) van a la raíz, y sus módulos quedan privados. Se pueden mover o partir en el futuro sin cambiar ni una línea del código que los usa. Los módulos con varios tipos relacionados (`show`, `catalog`) siguen públicos: `show::Capacity` se lee mejor que un `Capacity` suelto.

Para ver la API como la ve un usuario:

```bash
cargo doc -p taquilla-domain --no-deps --open
```

> [!NOTE]
> **Así evolucionó.** Hasta el capítulo 06 todos los módulos eran públicos y los ejemplos importaban `taquilla_domain::money::Money`. Desde aquí es `taquilla_domain::Money`.

## Documentación que compila

Rust tiene dos tipos de comentario de documentación:

- **`///`** documenta el elemento que viene a continuación.
- **`//!`** documenta el elemento que lo contiene: el módulo o el crate. Cada fichero de Taquilla empieza con uno.

[`lib.rs`](../../crates/domain/src/lib.rs#L19-L21 "#![warn(missing_docs)]") activa `#![warn(missing_docs)]`: cada elemento público (tipos, funciones, campos, variantes) necesita documentación, y como la CI compila con `-D warnings`, olvidarla rompe la compilación. Clippy *pedantic* añade más exigencias: las funciones que devuelven `Result` deben tener una sección `# Errors`, y las que pueden hacer `panic`, una sección `# Panics`.

### Doctests

Los bloques de código de la documentación **se compilan y ejecutan** con `cargo test`. Ejemplos en Taquilla:

- La [documentación del crate](../../crates/domain/src/lib.rs#L1-L17 "//! Taquilla domain") muestra la fachada en uso.
- [`page`](../../crates/domain/src/catalog.rs#L284-L302 "pub fn page<T>") documenta los casos límite.
- [`reserve`](../../crates/domain/src/error.rs#L85-L107 "pub fn reserve") muestra el éxito y el error.
- Los [errores de ownership provocados](errores-ownership.md) son una página de este curso incluida como documentación con `#[doc = include_str!(...)]`: cada ejemplo `compile_fail` debe fallar **con el código de error documentado**, o el test falla.

Trucos útiles:

| Sintaxis | Efecto |
|----------|--------|
| `# línea oculta` | Se compila pero no se muestra |
| `# Ok::<(), MiError>(())` | Permite usar `?` en el ejemplo |
| ` ```compile_fail,E0382 ` | El ejemplo debe fallar con ese error |
| ` ```no_run ` | Se compila pero no se ejecuta (red, disco) |
| ``[`Money`]`` | Enlace a otro tipo, comprobado por `rustdoc` |

> [!IMPORTANT]
> **La documentación no se queda obsoleta.** En Java, un ejemplo de Javadoc que deja de compilar no avisa a nadie. En Rust, un doctest roto hace fallar `cargo test`, y un enlace a un tipo que ya no existe hace fallar `cargo doc` con `-D warnings`. La documentación forma parte del contrato que la CI comprueba.

## Tres tipos de test

| Tipo | Dónde | Qué ve | Se ejecuta con |
|------|-------|--------|----------------|
| Unitario | `#[cfg(test)] mod tests` dentro de cada fichero | **Todo**, incluido lo privado | `cargo test` |
| Integración | `tests/*.rs` | Solo la API pública | `cargo test --test booking_flow` |
| Doctest | Bloques de código en `///` y `//!` | Solo la API pública | `cargo test --doc` |

`#[cfg(test)]` compila el módulo solo al ejecutar tests: no ocupa nada en el binario final.

### El test de integración

Cada fichero de `tests/` se compila como un **crate aparte** que depende de `taquilla_domain` igual que lo haría cualquier otro. [`booking_flow.rs`](../../crates/domain/tests/booking_flow.rs#L22-L81 "fn book_pay_and_issue_concert_tickets") recorre una compra entera usando solo la API pública:

1. Busca un concierto en el catálogo de ejemplo.
2. Interpreta la petición `"floor:2"` con `LineRequest`.
3. Calcula el precio con la política de conciertos al 60 % de ocupación.
4. Reserva las plazas.
5. Crea la reserva, la paga y emite las entradas.

Si algún paso necesitara algo privado, el test no compilaría: es la prueba de que la API pública basta para el caso de uso.

Fíjate en tres detalles:

- **Los tests devuelven `Result`.** Con `-> Result<(), Box<dyn Error>>` se puede usar `?` en lugar de `unwrap()` en cada paso.
- **El reloj se inyecta.** La función [`now()`](../../crates/domain/tests/booking_flow.rs#L17-L20 "fn now()") devuelve siempre el mismo instante. Un test que llama a `Utc::now()` puede fallar según la hora a la que se ejecute.
- **Sin orden ni estado compartido.** `cargo test` ejecuta los tests en paralelo; cada uno construye sus propios datos.

### Dobles de prueba sin frameworks

En Java usarías Mockito. En Rust, lo habitual es que la dependencia sea un *trait* y el test implemente una versión a mano. [`ShowRepository`](../../crates/domain/src/repository.rs#L12-L19 "pub trait ShowRepository") ya tiene dos implementaciones: `InMemoryShowRepository` y `Catalog`. En el capítulo 11 aparecerá la de Postgres, y los tests de la lógica podrán seguir usando la de memoria. Si de verdad hace falta un *mock* con expectativas, existe el crate `mockall`.

### Elegir qué ejecutar

```bash
cargo test -p taquilla-domain                  # todo el crate
cargo test -p taquilla-domain catalog          # tests cuyo nombre contiene "catalog"
cargo test -p taquilla-domain --test booking_flow
cargo test -p taquilla-domain --doc
cargo test -p taquilla-domain -- --nocapture   # muestra los println! de los tests
```

## Clippy y lints

Los lints se configuran una vez para todo el workspace en [`[workspace.lints]`](../../Cargo.toml#L79-L93 "[workspace.lints.rust] .. must_use_candidate"), y cada crate los hereda con `[lints] workspace = true`:

- `unsafe_code = "forbid"`: el dominio no necesita `unsafe`, y `forbid` impide que nadie lo reactive localmente.
- Clippy `all` y `pedantic` como avisos, que la CI convierte en errores.
- Dos lints *pedantic* relajados, con su motivo en el propio fichero: `module_name_repetitions` (prohíbe nombres como `ShowRepository` dentro de `repository`, que aquí son deliberados) y `must_use_candidate` (demasiado ruidoso; Taquilla pone `#[must_use]` a mano donde ignorar el resultado sería un error).

Si alguna vez hay que desactivar un lint en un punto concreto, mejor `#[expect(clippy::lint, reason = "...")]` que `#[allow]`: `expect` avisa cuando el lint deja de dispararse y la excepción ya sobra.

> [!WARNING]
> Clippy añade lints en cada versión. Al actualizar a Rust 1.100, el lint nuevo `assert_is_empty` rompió la CI de este repositorio: pide `assert_eq!(x, [])` en lugar de `assert!(x.is_empty())` para que el fallo muestre el valor. No lo desactives: lee la explicación con `cargo clippy --explain` y aplica el cambio.

## La CI

[`ci.yml`](../../.github/workflows/ci.yml) ejecuta en cada *push* y *pull request*:

1. `cargo fmt --all --check`: formato.
2. `cargo clippy --workspace --all-targets -- -D warnings`: lints, también en tests y ejemplos.
3. `cargo test --workspace`: unitarios, integración y doctests.
4. `cargo doc --workspace --no-deps` con `RUSTDOCFLAGS=-D warnings`: documentación completa y sin enlaces rotos.
5. `course-site sync --check` y `build`: los enlaces de este curso apuntan al código actual y la web se genera.

```mermaid
flowchart LR
    push(["push o pull request"]) --> fmt["cargo fmt --check<br/>formato"]
    fmt --> clippy["cargo clippy<br/>lints como errores"]
    clippy --> test["cargo test<br/>unitarios, integración, doctests"]
    test --> doc["cargo doc<br/>documentación sin avisos"]
    doc --> site["course-site<br/>enlaces y web del curso"]
    site --> ok(["se puede mezclar"])
```

Si un paso falla, los siguientes no se ejecutan y el cambio no se puede mezclar.

Un segundo trabajo, `coverage`, mide la cobertura de líneas con `cargo llvm-cov` y la publica en el resumen de la ejecución. Es informativo: la cobertura es una pista sobre qué falta probar, no un objetivo en sí.

¿Y si cambias una firma pública? En un crate publicado, `cargo semver-checks` compara la API con la última versión y avisa de los cambios incompatibles antes de publicar. Taquilla no publica sus crates, así que basta con que compilen los servicios que los usan.

## Pruébalo tú

```bash
git switch feature/m07-modules-tests
cargo doc -p taquilla-domain --no-deps --open
cargo test -p taquilla-domain --test booking_flow
```

Experimentos:

1. Escribe `use taquilla_domain::money::Money;` en `tests/booking_flow.rs` y lee el error (E0603: el módulo es privado).
2. Borra el comentario de un campo de `Show` y ejecuta `cargo build`.
3. Añade a un doctest una línea que falle y ejecuta `cargo test --doc`.
4. Cambia `pub(crate)` por `pub` en `search_key` y mira dónde aparece en `cargo doc`.

## Comprueba lo que sabes

```quiz
? ¿Qué hace `pub use money::Money;` en `lib.rs` si `mod money;` es privado?
- [ ] Nada: un módulo privado no se puede reexportar
- [x] Hace que `Money` sea accesible como `taquilla_domain::Money`, aunque la ruta `taquilla_domain::money` no lo sea
- [ ] Copia el tipo a la raíz del crate
> La reexportación publica el nombre, no el módulo. El código de fuera solo conoce la ruta de la fachada.

? ¿Por qué un test en `tests/` no puede leer `booking.status` directamente?
- [ ] Porque los tests de integración no pueden usar campos
- [x] Porque se compila como un crate aparte y solo ve la API pública
- [ ] Porque `status` no implementa `Debug`
> Los tests unitarios, dentro del módulo, sí pueden. Los de integración usan el crate como cualquier otro cliente.

? ¿Qué diferencia hay entre `pub(crate)` y `pub` dentro de un módulo privado?
- [x] Ninguna en lo que se ve desde fuera, pero `pub(crate)` lo deja explícito y no permite reexportarlo como público
- [ ] `pub(crate)` es más rápido
- [ ] `pub` dentro de un módulo privado lo hace visible desde fuera
> Un `pub` dentro de un módulo privado solo es accesible si alguien lo reexporta. `pub(crate)` impide hacerlo por error.

? Un ejemplo en un comentario `///` deja de compilar tras un cambio. ¿Qué pasa?
- [ ] Nada, son comentarios
- [ ] Solo falla `cargo doc`
- [x] Falla `cargo test`, porque los doctests se compilan y ejecutan
> Por eso la documentación de un crate de Rust rara vez se queda obsoleta.

? ¿Por qué el test de integración usa una función `now()` fija en lugar de `Utc::now()`?
- [ ] Porque `Utc::now()` no existe en los tests
- [x] Para que el resultado no dependa de cuándo se ejecuta
- [ ] Porque `chrono` es lento
> Un test que depende del reloj real puede fallar un día cualquiera. El dominio recibe el instante como parámetro.
```

## Autoevaluación

- [ ] Sé qué diferencia hay entre `mod`, `use` y `pub use`.
- [ ] Puedo explicar por qué `tests/` solo ve la API pública y los tests dentro de `src/` ven todo.
- [ ] Sé cómo descubriría un cambio incompatible en la API antes de publicar.
- [ ] Mis tests no dependen del orden ni del reloj real.
- [ ] La CI falla si alguien deja un aviso de Clippy o un elemento público sin documentar.

## Trampas habituales

- Hacer todo `pub` «para que compile». Empieza privado y abre solo lo necesario.
- `use modulo::*` generalizado: no se sabe de dónde viene cada nombre. Solo en `mod tests { use super::*; }`.
- Tests que dependen de `Utc::now()`, de variables de entorno o del orden de ejecución.
- Desactivar un lint de Clippy en lugar de entender el consejo.

## Para profundizar

- *The Rust Programming Language*, capítulos 7 (módulos), 11 (tests) y 14 (más sobre Cargo).
- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html): nombres, documentación e interoperabilidad.
- *Effective Rust*, ítems 22 (minimizar visibilidad), 27 (documentar la API pública), 29 (Clippy) y 30 (más allá de los tests unitarios).
- Rustlings: `modules`, `tests`, `clippy`.

---

Anterior: [06 · Colecciones, iteradores y serde](06-colecciones-serde.md) · [Índice](README.md) · Siguiente: [08 · Lifetimes y estado compartido](08-lifetimes-estado-compartido.md)
