# 01 · Entorno, Cargo y workspace

<!-- course: phase="A · Lenguaje" hours="3-4" summary="Toolchain, Cargo y el esqueleto del repositorio como workspace de varios crates." -->

**Rama:** `feature/m01-workspace` · **OpenSpec:** [`m01-workspace`](../../openspec/changes/archive/2026-12-10-m01-workspace/proposal.md) · **Plan original:** [módulo 01](../plan/01-entorno-cargo.md)

## Qué vas a aprender

- Qué hacen `rustup`, `rustc` y `cargo`, y por qué en Rust una sola herramienta sustituye a Maven, Surefire, Checkstyle y Javadoc.
- Qué es un **crate**, en qué se diferencia una biblioteca de un binario y cómo se agrupan en un **workspace**.
- Qué son las **ediciones** de Rust y por qué no rompen la compatibilidad.
- Cómo se centralizan versiones, *lints* y perfiles de compilación.
- Tus primeras piezas de sintaxis: funciones, `&'static str`, `const fn`, macros y tests de documentación.

## Puente desde Java

| Java | Rust |
|------|------|
| JDK + Maven/Gradle | `rustup` (instala el toolchain) + `cargo` (build, dependencias, tests, docs) |
| `pom.xml` | `Cargo.toml` |
| Proyecto multimódulo | Workspace |
| Artefacto `.jar` | Crate (biblioteca `lib.rs` o binario `main.rs`) |
| Maven Central / Javadoc online | crates.io / docs.rs |
| `mvn verify` | `cargo test` |
| Checkstyle, google-java-format | `cargo clippy`, `cargo fmt` |
| `mvn javadoc:javadoc` | `cargo doc --open` |
| Versión de Java en `maven.compiler.release` | Edición en `edition = "2024"` y toolchain en `rust-toolchain.toml` |
| Bytecode para la JVM | Binario nativo por plataforma, sin runtime ni recolector de basura |

## Las piezas del entorno

En Java montas el entorno con varias herramientas de distintos autores: un JDK, Maven o Gradle, plugins de tests, de formato y de análisis. En Rust todas vienen juntas y las instala `rustup`. Ese conjunto, con una versión concreta del compilador, se llama **toolchain**.

```mermaid
flowchart LR
    rustup["rustup<br/>instala y actualiza"] --> toolchain
    subgraph toolchain ["Toolchain: una versión de Rust"]
        cargo["cargo<br/>la herramienta diaria"]
        rustc["rustc<br/>compilador"]
        clippy["clippy<br/>análisis estático"]
        rustfmt["rustfmt<br/>formato"]
        rustdoc["rustdoc<br/>documentación"]
        cargo --> rustc
        cargo --> clippy
        cargo --> rustfmt
        cargo --> rustdoc
    end
    registry[("crates.io<br/>registro de paquetes")] -->|"descarga dependencias"| cargo
    rustc --> target["target/<br/>binarios nativos"]
```

Casi nunca llamarás a `rustc`, `clippy` o `rustdoc` directamente: se lo pides a Cargo.

| Quiero... | Comando | En Maven |
|-----------|---------|----------|
| Crear un proyecto | `cargo new nombre` | `mvn archetype:generate` |
| Comprobar que compila, sin generar binario | `cargo check` | — |
| Compilar | `cargo build` (añade `--release` para optimizar) | `mvn compile` |
| Compilar y ejecutar | `cargo run` | `mvn exec:java` |
| Ejecutar los tests | `cargo test` | `mvn test` |
| Analizar el código | `cargo clippy` | Checkstyle, SpotBugs |
| Formatear | `cargo fmt` | google-java-format |
| Generar la documentación | `cargo doc --open` | `mvn javadoc:javadoc` |
| Añadir una dependencia | `cargo add serde` | Editar el `pom.xml` |

En un workspace con varios crates, `-p nombre` elige uno (`cargo test -p taquilla-domain`) y `--workspace` los recorre todos.

### Vocabulario del capítulo

| Término | Qué es |
|---------|--------|
| Toolchain | Compilador, Cargo y herramientas de una versión concreta de Rust |
| *Crate* | Lo que se compila de una vez: una biblioteca o un ejecutable |
| Paquete | Un directorio con `Cargo.toml`; contiene uno o varios crates. En la práctica se usan como sinónimos |
| Workspace | Varios paquetes que se compilan juntos y comparten versiones de dependencias |
| crates.io | El registro público de paquetes, como Maven Central |
| *Feature* | Un interruptor de un crate que activa código o dependencias opcionales. Ejemplo: `serde` solo genera código con `features = ["derive"]` |
| *Lint* | Un aviso del compilador o de Clippy sobre código correcto pero sospechoso o poco idiomático |
| Edición | El «dialecto» del lenguaje que usa un crate: 2015, 2018, 2021 o 2024 |
| Perfil | Un conjunto de opciones de compilación: `dev` (rápido de compilar) y `release` (rápido de ejecutar) |
| `target/` | La carpeta donde Cargo deja todo lo que compila |

## El toolchain: rustup, rustc y cargo

`rustup` instala y actualiza compiladores (equivale a SDKMAN! para el JDK). `rustc` es el compilador, que rara vez llamarás a mano. `cargo` es la herramienta que usarás a diario.

El repositorio fija el toolchain en [`rust-toolchain.toml`](../../rust-toolchain.toml#L1-L4 "[toolchain]"): al entrar en el directorio, `rustup` descarga la versión estable con `rustfmt` y `clippy` si no la tienes. Es como un *Maven Wrapper* que además trae el compilador.

```bash
rustup update            # actualiza el toolchain estable
cargo --version          # cargo 1.100.0 o posterior
cargo check              # comprueba tipos y préstamos sin generar binario (muy rápido)
cargo build              # compila en modo debug en target/debug
cargo run -p taquilla-catalog -- --version
cargo test --workspace   # tests unitarios, de integración y de documentación
cargo fmt && cargo clippy --workspace --all-targets -- -D warnings
```

> [!TIP]
> Usa `cargo check` mientras escribes código: no genera binario y en un proyecto mediano tarda una fracción de `cargo build`. rust-analyzer en tu editor hace lo mismo en segundo plano.

## Crates: bibliotecas y binarios

Un **crate** es la unidad de compilación de Rust. Hay dos tipos:

- **Biblioteca**: su raíz es `src/lib.rs`. Expone tipos y funciones a otros crates. Taquilla tiene [`crates/domain`](../../crates/domain), que contendrá todo el modelo de negocio sin I/O.
- **Binario**: su raíz es `src/main.rs` y define `fn main()`. Cada servicio (`services/catalog`, `services/booking`...) será un binario.

El [`Cargo.toml` del dominio](../../crates/domain/Cargo.toml#L1-L9 "[package]") declara el nombre del paquete y hereda versión y edición del workspace. El del [catálogo](../../services/catalog/Cargo.toml#L12-L28 "taquilla-domain = {") depende del dominio con `taquilla-domain.workspace = true` (desde el capítulo 10, `taquilla-domain = { workspace = true, features = [...] }` para activar además una *feature*), que a su vez apunta por ruta al directorio del crate.

```compare
--- java
<!-- pom.xml del servicio -->
<dependency>
  <groupId>com.taquilla</groupId>
  <artifactId>domain</artifactId>
  <version>${project.version}</version>
</dependency>
--- rust
# services/catalog/Cargo.toml
[dependencies]
taquilla-domain.workspace = true

# Cargo.toml raíz
[workspace.dependencies]
taquilla-domain = { path = "crates/domain" }
```

Fíjate en un detalle: el paquete se llama `taquilla-domain` (con guion), pero en el código se importa como `taquilla_domain` (con guion bajo). Cargo hace la conversión porque los identificadores de Rust no admiten guiones.

## El workspace

El [`Cargo.toml` raíz](../../Cargo.toml#L1-L3 "[workspace]") convierte el repositorio en un workspace:

- `resolver = "3"` es el resolvedor de dependencias de la edición 2024; tiene en cuenta la versión mínima de Rust (`rust-version`) de cada crate al elegir versiones.
- `members` usa *globs*: cualquier crate nuevo en `crates/`, `services/` o `tools/` entra solo, sin tocar la raíz.

Así queda el workspace al final del curso. Cada flecha es una dependencia declarada en un `Cargo.toml`: las bibliotecas de `crates/` se compilan dentro de cada servicio que las usa.

```mermaid
flowchart TB
    subgraph services ["services/ · binarios, uno por servicio"]
        catalog
        booking
        gateway
        payments
        tickets
        notifications
    end
    subgraph crates ["crates/ · bibliotecas compartidas"]
        domain["taquilla-domain<br/>modelo y reglas, sin I/O"]
        events["taquilla-events<br/>eventos y bus"]
        proto["taquilla-proto<br/>contrato gRPC"]
        service["taquilla-service<br/>arranque común"]
    end
    services --> domain
    services --> service
    catalog & booking & payments & tickets & notifications --> events
    booking & gateway --> proto
    events --> domain
```

En este capítulo solo existen `taquilla-domain` y `catalog`; el resto llega cuando el curso lo necesita. Además están `crates/basics` (los ejemplos del capítulo 00) y `tools/course-site` (el generador de esta web).

Todos los miembros comparten **un único `Cargo.lock`** y **una única carpeta `target/`**. La primera compilación de dependencias es lenta; las siguientes son incrementales y se reutilizan entre crates.

Tres secciones centralizan decisiones que en Maven repartirías entre el *parent POM* y plugins:

1. [`[workspace.package]`](../../Cargo.toml#L5-L12 "[workspace.package]"): edición, versión, licencia y `rust-version` heredados con `version.workspace = true`.
2. [`[workspace.dependencies]`](../../Cargo.toml#L14-L77 "[workspace.dependencies]"): cada versión se escribe una sola vez. Es el equivalente de `<dependencyManagement>`.
3. [`[workspace.lints]`](../../Cargo.toml#L79-L83 "[workspace.lints.rust]") y [sus reglas de Clippy](../../Cargo.toml#L85-L93 "[workspace.lints.clippy]"): prohibimos `unsafe` en todo el proyecto y activamos el grupo `pedantic` de Clippy, más estricto que el habitual. Cada crate lo adopta con [`[lints] workspace = true`](../../crates/domain/Cargo.toml#L35-L36 "[lints]").

> [!IMPORTANT]
> **`unsafe_code = "forbid"`.** Rust tiene un subconjunto `unsafe` que permite desreferenciar punteros crudos o llamar a C, y en el que el compilador deja de comprobar ciertas garantías de memoria. Java no tiene nada comparable (lo más cercano sería `sun.misc.Unsafe`). Taquilla no lo necesita: todo el proyecto se escribe en Rust *seguro*, y el *lint* lo convierte en error de compilación.

### ¿Se versiona `Cargo.lock`?

Sí, en un repositorio que produce binarios. `Cargo.lock` fija la versión exacta de cada dependencia transitiva, así que dos personas (o la CI) compilan exactamente lo mismo. Si lo ignoras, `cargo` resolverá las versiones más recientes compatibles con cada `Cargo.toml` y dos builds del mismo commit podrían diferir. Para bibliotecas publicadas en crates.io, el `Cargo.lock` no afecta a quien las usa.

## Perfiles de compilación

`cargo build` usa el perfil `dev` (sin optimizar, con información de depuración). `cargo build --release` usa el perfil `release`, que en Taquilla está [ajustado al máximo](../../Cargo.toml#L95-L101 "[profile.release]"):

| Opción | Efecto | Coste |
|--------|--------|-------|
| `opt-level = 3` | Optimización máxima | Compilación más lenta |
| `lto = "fat"` | Optimiza entre crates (*link-time optimization*) | Enlazado mucho más lento |
| `codegen-units = 1` | El compilador ve todo el crate a la vez | Menos paralelismo al compilar |
| `panic = "abort"` | Un pánico termina el proceso sin desenrollar la pila | No se puede capturar un pánico |
| `strip = true` | Elimina símbolos del binario | Trazas de fallo menos legibles |

Además, en `dev` [compilamos las dependencias con `opt-level = 1`](../../Cargo.toml#L110-L112 "[profile.dev.package."): tu código se compila rápido y depurable, pero Tokio, SQLx o serde no son artificialmente lentos en los tests. En el módulo 17 medirás el efecto de cada opción.

> [!IMPORTANT]
> **No hay JIT ni calentamiento.** En Java, el rendimiento depende de lo que el JIT haya optimizado en ejecución. En Rust, todo se decide al compilar: el binario rinde igual en la primera petición que en la millonésima, y el perfil de compilación es tu principal palanca.

## Ediciones

Una **edición** (2015, 2018, 2021, 2024) es un conjunto de reglas de sintaxis que un crate elige en su `Cargo.toml`. Permiten introducir cambios incompatibles en el lenguaje (nuevas palabras reservadas, reglas de préstamo más precisas) **sin romper el ecosistema**: un crate de la edición 2024 puede depender de uno de 2015 y al revés, porque todos se compilan al mismo formato interno.

> [!IMPORTANT]
> **Las ediciones no tienen equivalente en Java.** En Java, una versión nueva del lenguaje obliga a todo el proyecto a compilarse con ella (`--release 21`). En Rust, cada crate elige su edición y conviven en el mismo binario. `cargo fix --edition` migra el código automáticamente.

## Tu primer código

El dominio expone [`version()`](../../crates/domain/src/lib.rs#L47-L58 "pub const fn version"):

```rust
pub const fn version() -> &'static str {
    "taquilla 0.1"
}
```

Hay cuatro ideas nuevas en tres líneas:

1. **Sin `return` ni `;` final.** En Rust casi todo es una **expresión** que produce un valor. El cuerpo de una función devuelve el valor de su última expresión. Si añades `;`, la conviertes en sentencia y la función devolvería `()` (el tipo vacío), y el compilador protestaría.
2. **`&'static str`** es una **referencia prestada** a un texto que vive durante todo el programa, porque está grabado en el propio binario. Lo explicaremos a fondo en el capítulo 02 (préstamos) y el 08 (*lifetimes*). Por ahora: es como un `String` literal de Java, pero sin objeto en el montón.
3. **`const fn`** se puede evaluar **en tiempo de compilación**. Java no tiene nada parecido: sus constantes `static final` se inicializan al cargar la clase.
4. **`#[must_use]`** hace que el compilador avise si alguien llama a la función y descarta el resultado.

El binario del catálogo la usa en su [`main`](../../services/catalog/src/main.rs#L56-L59 "any(|arg| arg =="):

```rust
fn main() {
    println!("{}", taquilla_domain::version());
}
```

> [!NOTE]
> **Así evolucionó.** Desde el capítulo 10 el catálogo es un servidor HTTP y `main` es asíncrona. La versión se imprime con `cargo run -p taquilla-catalog -- --version`; todo lo que va después de `--` son argumentos para el programa, no para Cargo.

> [!IMPORTANT]
> **`println!` es una macro, no una función.** El `!` lo delata. Una macro genera código en tiempo de compilación: `println!` comprueba que el número de `{}` coincide con los argumentos **al compilar**, algo que `String.format` de Java solo descubre en ejecución. Verás más macros: `vec!`, `format!`, `assert_eq!`, `matches!`...

Prueba a romperlo: el siguiente ejemplo tiene un argumento de más y no compila.

```rust,compile_fail
fn main() {
    let version = "taquilla 0.1";
    println!("versión: {}", version, "sobra");
}
```

### Variables inmutables por defecto

En Java las variables son mutables salvo que escribas `final`. En Rust es al revés:

```rust,run
fn main() {
    let titulo = "Concierto de jazz";
    let mut vendidas = 0;      // `mut` es la excepción explícita
    vendidas += 2;
    println!("{titulo}: {vendidas} entradas vendidas");
    // titulo = "otro";        // error[E0384]: no se puede asignar dos veces a una variable inmutable
}
```

Observa también `{titulo}`: desde Rust 2021 la macro puede capturar variables por su nombre dentro del texto.

## Tests y documentación ejecutable

La función `version` tiene dos tests:

- Un **test unitario** en un [módulo `tests`](../../crates/domain/src/lib.rs#L69-L77 "mod tests") marcado con `#[cfg(test)]`, que solo se compila al ejecutar `cargo test`. Vive en el mismo fichero que el código (no hay carpeta `src/test` separada) y puede ver elementos privados.
- Un **doctest**: el bloque de código del comentario `///` se compila y ejecuta como test. La documentación no puede quedarse desfasada sin que `cargo test` falle.

```compare
--- java
/**
 * Devuelve la versión.
 * {@code version()} → "taquilla 0.1"   // no se comprueba nunca
 */
public static String version() { return "taquilla 0.1"; }

@Test void versionIsStable() { assertEquals("taquilla 0.1", version()); }
--- rust
/// Devuelve la versión.
///
/// ```
/// assert_eq!(taquilla_domain::version(), "taquilla 0.1"); // se ejecuta
/// ```
pub const fn version() -> &'static str { "taquilla 0.1" }

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_stable() { assert_eq!(super::version(), "taquilla 0.1"); }
}
```

> [!IMPORTANT]
> **`#[cfg(...)]` es compilación condicional.** El código marcado con `#[cfg(test)]` ni siquiera existe en el binario de producción. Java no tiene preprocesador ni compilación condicional; lo más parecido son los *profiles* de Maven, pero actúan sobre ficheros enteros, no sobre fragmentos de código.

## La herramienta del curso

Este curso se genera con [`tools/course-site`](../../tools/course-site), un binario del propio workspace. Es Rust de verdad y lo irás entendiendo a medida que avances:

- [`main`](../../tools/course-site/src/main.rs#L23-L61 "fn main") lee argumentos sin dependencias externas y devuelve un `ExitCode`.
- [`locate`](../../tools/course-site/src/links.rs#L54-L74 "pub fn locate") encuentra el rango de líneas de cada enlace del curso. Así, si el código se mueve, `cargo run -p course-site -- sync` actualiza los enlaces y la CI falla si alguien lo olvida.
- [`render`](../../tools/course-site/src/render.rs#L108-L130 "pub fn render") convierte el Markdown en HTML con los cuestionarios y la vista de código.

Vuelve a mirarlo tras el capítulo 06 (iteradores) y el 08 (*lifetimes*): `Event<'_>` y `CowStr` son préstamos en acción.

## Pruébalo tú

```bash
git clone https://github.com/vmvalle/taquilla-rs && cd taquilla-rs
git switch feature/m01-workspace         # o develop, cuando esté integrado
cargo run -p taquilla-catalog -- --version   # imprime: taquilla 0.1
cargo test --workspace                   # incluye el doctest de version()
cargo doc -p taquilla-domain --open      # la documentación de tu crate
cargo run -p course-site -- build        # genera la web en site-dist/
python3 -m http.server -d site-dist 8000 # y ábrela en http://localhost:8000
```

Experimentos recomendados:

1. Añade un `;` al final de `"taquilla 0.1"` en `version()` y lee el error (`E0308`, tipos incompatibles).
2. Cambia el texto en `version()` y ejecuta `cargo test`: falla el test unitario **y** el doctest.
3. Ejecuta `cargo build --release` y compara el tamaño de `target/release/taquilla-catalog` con el de `target/debug/`.

## Comprueba lo que sabes

```quiz
? ¿Qué diferencia hay entre `cargo check` y `cargo build`?
- [ ] `cargo check` solo comprueba el formato del código
- [x] `cargo check` hace el análisis de tipos y préstamos pero no genera el binario
- [ ] `cargo check` ejecuta los tests sin compilar
> `check` ejecuta todas las fases del compilador salvo la generación de código, que es la más lenta. Por eso es el comando ideal mientras escribes.

? En un workspace con seis servicios, ¿cuántos `Cargo.lock` hay?
- [x] Uno, en la raíz, compartido por todos los crates
- [ ] Uno por crate
- [ ] Ninguno: los workspaces no usan `Cargo.lock`
> Todos los miembros comparten un único `Cargo.lock` y una única carpeta `target/`, así que todos usan exactamente las mismas versiones.

? Un crate de la edición 2024 quiere usar una biblioteca escrita con la edición 2018. ¿Qué ocurre?
- [ ] No compila: hay que migrar la biblioteca a 2024
- [x] Funciona: cada crate se compila con su propia edición y son compatibles entre sí
- [ ] Funciona solo si se activa una opción de compatibilidad
> Las ediciones son locales a cada crate. Es la razón por la que Rust puede evolucionar sin dividir el ecosistema.

? ¿Qué devuelve esta función? `fn f() -> i32 { 40 + 2; }`
- [ ] 42
- [ ] 0
- [x] No compila: con `;` el cuerpo devuelve `()` en lugar de `i32`
> El `;` convierte la expresión en sentencia. El cuerpo termina sin expresión final y su valor es `()`, que no es un `i32`.

? ¿Por qué `println!` lleva `!`?
- [ ] Porque puede lanzar un pánico
- [x] Porque es una macro que genera código y valida el formato al compilar
- [ ] Porque escribe en la salida de error
> El `!` identifica las invocaciones de macros. `println!` comprueba en compilación que los marcadores `{}` encajan con los argumentos.
```

## Autoevaluación

- [ ] `cargo run -p taquilla-catalog -- --version` imprime `taquilla 0.1`.
- [ ] `cargo fmt --check` y `cargo clippy --workspace --all-targets -- -D warnings` pasan sin avisos.
- [ ] Sé explicar la diferencia entre `cargo check` y `cargo build`.
- [ ] Sé por qué `Cargo.lock` se versiona en un repositorio de binarios y qué pasa si se ignora.
- [ ] Sé qué es una edición y por qué no rompe la compatibilidad entre crates.
- [ ] Sé distinguir un crate de biblioteca de uno binario.

## Trampas habituales

- Esperar un «compilar y listo» como en Java: la primera compilación de dependencias es lenta; las siguientes son incrementales.
- Olvidar `target/` en el [`.gitignore`](../../.gitignore): pesa gigas.
- Declarar la versión de una dependencia en cada crate en lugar de en `[workspace.dependencies]`.
- Usar `cargo build` en cada cambio: `cargo check` ahorra mucho tiempo.

## Para profundizar

- *The Rust Programming Language*, capítulos 1 y 2.
- *The Cargo Book*: [Workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html), [Profiles](https://doc.rust-lang.org/cargo/reference/profiles.html) y [Lints](https://doc.rust-lang.org/cargo/reference/manifest.html#the-lints-section).
- *The Edition Guide*: [Rust 2024](https://doc.rust-lang.org/edition-guide/rust-2024/index.html).
- Rustlings: `intro`, `variables`, `functions`, `if`.

---

Anterior: [00 · Fundamentos del lenguaje](00-fundamentos.md) · [Índice](README.md) · Siguiente: [02 · Ownership y borrowing](02-ownership-borrowing.md)
