# 04 · Gestión de errores

<!-- course: phase="A · Lenguaje" hours="5-6" summary="Result, el operador ?, thiserror para bibliotecas y anyhow para binarios: los errores de reservar entradas." -->

**Rama:** `feature/m04-errors` · **OpenSpec:** [`m04-errors`](../../openspec/changes/archive/2026-12-10-m04-errors/proposal.md) · **Plan original:** [módulo 04](../plan/04-errores.md)

## Qué vas a aprender

- Por qué Rust no tiene excepciones y cómo `Result<T, E>` las sustituye.
- Qué hace exactamente el operador `?`, incluida la conversión con `From`.
- Diseñar errores de dominio con `thiserror` y cuándo usar `anyhow`.
- Distinguir un error esperado (`Result`) de un bug (`panic!`).
- Implementar `FromStr` para parsear texto del exterior.

## Puente desde Java

| Java | Rust |
|------|------|
| Excepciones comprobadas (`throws`) | `Result<T, E>`: el fallo forma parte del tipo de retorno |
| Excepciones no comprobadas | `panic!`, reservado para **bugs** y estados imposibles |
| `try / catch` | `match` sobre el `Result`, o propagación con `?` |
| Jerarquía de excepciones | Un `enum` con una variante por causa |
| `getCause()` | `source()`, generado con `#[source]` o `#[from]` |
| `Optional` en retornos | `Option<T>` cuando la ausencia no es un error |
| `catch (Exception e)` para registrar | `anyhow::Error` en el `main` de un binario |

> [!IMPORTANT]
> **No hay excepciones.** Una función que puede fallar lo dice en su firma (`-> Result<u32, BookingError>`), y quien llama **no puede ignorarlo**: `Result` está marcado con `#[must_use]` y el compilador avisa si lo descartas. No hay flujo de control oculto ni `finally`: el error es un valor más, que se devuelve, se transforma y se compone como cualquier otro.

## Tres formas de decir «algo no ha ido bien»

Java tiene un mecanismo, la excepción, para situaciones muy distintas. Rust las separa en tres, y elegir bien entre ellas es la mitad del capítulo:

| Situación | Ejemplo en Taquilla | Herramienta | Quien llama... |
|-----------|---------------------|-------------|----------------|
| El valor puede no existir, y es normal | Buscar una zona que no está en el aforo | `Option<T>` | decide qué hacer sin valor |
| La operación puede fallar por una causa esperada | Pedir más entradas de las que quedan | `Result<T, E>` | decide qué hacer con el error, o lo propaga con `?` |
| El programa ha llegado a un estado que no debería existir | Un índice fuera de rango por un error de lógica | `panic!` | no hace nada: es un bug y hay que arreglarlo |

```mermaid
flowchart TD
    start{"¿Puede ocurrir en un<br/>programa correcto?"}
    start -->|"No: sería un bug"| panic["panic!, unwrap, expect<br/>el hilo se detiene"]
    start -->|"Sí"| why{"¿Hay que explicar<br/>por qué falló?"}
    why -->|"No, solo falta el valor"| option["Option&lt;T&gt;<br/>Some(valor) o None"]
    why -->|"Sí, hay causas distintas"| result["Result&lt;T, E&gt;<br/>Ok(valor) o Err(causa)"]
```

La diferencia práctica con las excepciones: un `Result` **no salta**. Viaja como valor de retorno por el camino normal del programa. Si una función llama a otra que puede fallar, tiene que hacer algo con ese `Result` en esa misma línea: mirarlo con `match`, transformarlo o pasárselo a su propio llamante con `?`. No hay un `catch` lejano que lo recoja por sorpresa.

Dos nombres de crates aparecen en el capítulo. Los dos son bibliotecas pequeñas que ahorran código repetitivo, no *frameworks*:

| Crate | Qué hace | Dónde se usa |
|-------|----------|--------------|
| `thiserror` | Genera el mensaje y las conversiones de **tus** tipos de error a partir de atributos | En bibliotecas, como `taquilla-domain` |
| `anyhow` | Un tipo de error que acepta cualquier otro y le añade contexto | En el `main` de un programa y en ejemplos |

## `Result` y el operador `?`

`Result<T, E>` es un enum con dos variantes: `Ok(T)` y `Err(E)`. Podrías tratarlo siempre con `match`, pero el patrón «si es error, devuélvelo; si no, sigue» es tan común que tiene operador propio.

[`reserve`](../../crates/domain/src/error.rs#L85-L107 "pub fn reserve") valida la cantidad y comprueba el aforo:

```rust
pub fn reserve(available: u32, requested: u32) -> Result<u32, BookingError> {
    let requested = validate_quantity(requested)?;
    available
        .checked_sub(requested)
        .ok_or(BookingError::InsufficientCapacity { requested, available })
}
```

`validate_quantity(requested)?` equivale a:

```rust
let requested = match validate_quantity(requested) {
    Ok(value) => value,
    Err(e) => return Err(From::from(e)), // ← la conversión es la clave
};
```

```mermaid
flowchart LR
    call["validate_quantity(requested)?"] --> check{"¿Qué devolvió?"}
    check -->|"Ok(valor)"| go["la expresión vale ese valor<br/>y la función continúa"]
    check -->|"Err(e)"| conv["From::from(e)<br/>convierte el error"]
    conv --> ret["return Err(...)<br/>la función termina aquí"]
```

Fíjate en el `From::from(e)`: `?` **convierte** el error al tipo de error de la función que lo usa. Por eso puedes mezclar errores de distintos tipos siempre que exista la conversión.

También hay un detalle de estilo: en lugar de `if requested > available { return Err(...) }`, `checked_sub` devuelve `None` si la resta se saldría de rango, y `ok_or` convierte ese `None` en el error. Es la misma lógica, sin posibilidad de restar mal.

## Errores de dominio con `thiserror`

[`BookingError`](../../crates/domain/src/error.rs#L19-L69 "pub enum BookingError") enumera las causas de negocio:

```rust
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum BookingError {
    #[error("session {0} does not exist")]
    SessionNotFound(u64),
    #[error("not enough capacity: requested {requested}, available {available}")]
    InsufficientCapacity { requested: u32, available: u32 },
    #[error("the quantity must be between 1 and {max}")]
    InvalidQuantity { max: u32 },
    #[error(transparent)]
    InvalidTransition(#[from] InvalidTransition),
}
```

> [!NOTE]
> **Así evolucionó.** El fragmento muestra el `enum` de este capítulo. Después creció: `SessionNotFound` pasó a llevar un `SessionId` (capítulo 05), llegaron `NoPricingPolicy` y `AmountOverflow` con los precios (capítulo 05) y `Storage` con la base de datos (capítulo 12). El enlace apunta a la versión actual.

`thiserror` genera, a partir de los atributos, la implementación de `Display` (el mensaje), de `std::error::Error` y de las conversiones `From`. Es una macro de *derive*: el código generado es el mismo que escribirías a mano, sin coste en ejecución.

```compare
--- java
public sealed class BookingException extends Exception
    permits SessionNotFound, InsufficientCapacity { ... }

public final class InsufficientCapacity extends BookingException {
    public InsufficientCapacity(int requested, int available) {
        super("not enough capacity: requested %d, available %d"
              .formatted(requested, available));
    }
}
--- rust
#[derive(Debug, Error)]
pub enum BookingError {
    #[error("not enough capacity: requested {requested}, available {available}")]
    InsufficientCapacity { requested: u32, available: u32 },
    // ...
}
```

Cada variante guarda **datos**, no un texto ya formateado. Así, en el capítulo 10 el *gateway* podrá traducir `InsufficientCapacity` a un HTTP 409 con un simple `match`, y en el 13 a un `RESOURCE_EXHAUSTED` de gRPC.

### Un error por frontera y conversiones con `#[from]`

Las transiciones del capítulo 03 siguen devolviendo su error propio y preciso, [`InvalidTransition`](../../crates/domain/src/booking.rs#L179-L187 "pub struct InvalidTransition"), al que ahora se le ha añadido el mensaje con `#[error(...)]`. `BookingError` lo envuelve con `#[from]`, que genera `impl From<InvalidTransition> for BookingError`. El test [`invalid_transition_converts_with_question_mark`](../../crates/domain/src/error.rs#L206-L222 "fn invalid_transition_converts_with_question_mark") muestra cómo `?` hace la conversión solo.

> [!TIP]
> Una función debería devolver el error **más estrecho** que describa lo que puede fallar. `mark_paid` solo puede fallar por una transición inválida, así que devolver `BookingError` (con `SessionNotFound`, etc.) obligaría a quien llama a tratar casos imposibles. Las conversiones `From` permiten ensanchar el error justo en la frontera donde hace falta.

## Parsear texto del exterior: `FromStr`

Una petición de reserva puede llegar como texto `"floor:2"`. [`LineRequest`](../../crates/domain/src/error.rs#L109-L116 "pub struct LineRequest") implementa [`FromStr`](../../crates/domain/src/error.rs#L139-L159 "impl FromStr for LineRequest"), que habilita `"floor:2".parse::<LineRequest>()`. Sus errores, en [`ParseLineError`](../../crates/domain/src/error.rs#L118-L137 "pub enum ParseLineError"), muestran las tres formas de construir un error:

| Variante | Cómo se crea |
|----------|--------------|
| `MissingSeparator(String)` | A mano, con `ok_or_else` sobre el `Option` de `split_once` |
| `EmptyZone` | A mano, con `return Err(...)` |
| `NotANumber(#[from] ParseIntError)` | Automático: `quantity.parse()?` convierte el `ParseIntError` |
| `OutOfRange(#[from] BookingError)` | Automático: `validate_quantity(...)?` convierte el `BookingError` |

La línea clave encadena dos `?` con dos conversiones distintas:

```rust
let quantity = validate_quantity(quantity.trim().parse()?)?;
```

Y la causa original no se pierde: el test [`the_cause_is_kept_as_source`](../../crates/domain/src/error.rs#L279-L284 "fn the_cause_is_kept_as_source") recupera el `ParseIntError` con `source()`, como `getCause()` en Java.

> [!NOTE]
> `ok_or(valor)` evalúa siempre su argumento; `ok_or_else(|| valor)` solo si hace falta. Para `MissingSeparator` usamos la segunda porque construir el error reserva memoria (`text.to_owned()`) y en el camino feliz no queremos pagar ese coste.

## Bibliotecas frente a binarios: `thiserror` y `anyhow`

| | Biblioteca (`taquilla-domain`) | Binario (`main` de un servicio, un ejemplo) |
|-|-------------------------------|---------------------------------------------|
| Crate | `thiserror` | `anyhow` |
| Tipo de error | Un `enum` propio por frontera | `anyhow::Error`, que acepta cualquier error |
| Quién decide | Quien llama, según la causa | Nadie: solo se informa y se termina |
| Contexto | En los datos de la variante | Con `.context("...")` |

El ejemplo [`load_catalog`](../../crates/domain/examples/load_catalog.rs#L17-L26 "fn load") lee un JSON del disco. Cada `?` añade una capa de contexto con [`with_context`](../../crates/domain/examples/load_catalog.rs#L19 "with_context"):

```bash
cargo run -p taquilla-domain --example load_catalog -- missing.json
```

```text
Error: could not read the catalog at missing.json

Caused by:
    No such file or directory (os error 2)
```

```bash
cargo run -p taquilla-domain --example load_catalog -- crates/domain/examples/broken.json
```

```text
Error: crates/domain/examples/broken.json is not a valid catalog JSON

Caused by:
    key must be a string at line 3 column 1
```

`main` devuelve `anyhow::Result<()>`: si es `Err`, Rust imprime el error con su cadena de causas y termina con código 1. Si defines `RUST_BACKTRACE=1`, `anyhow` añade la traza.

> [!WARNING]
> Una biblioteca **no** debería devolver `anyhow::Error` ni `Box<dyn Error>`: quien la usa perdería la posibilidad de distinguir causas con `match`. Por eso `taquilla-domain` solo tiene `anyhow` como dependencia de desarrollo, para sus ejemplos (mira su [`Cargo.toml`](../../crates/domain/Cargo.toml#L24-L27 "[dev-dependencies]")).

## `panic!`: solo para bugs

`panic!` (y `unwrap()`, `expect()`) detiene el hilo. Es el equivalente de una `IllegalStateException` que nadie debería capturar: un invariante roto, un bug.

- En la biblioteca de dominio no hay ningún `unwrap()` fuera de los tests.
- En el ejemplo [`domain_demo`](../../crates/domain/examples/domain_demo.rs#L10-L92 "fn main") hay un `expect` sobre una fecha literal que **no puede** ser inválida, con un mensaje que explica por qué.
- Recuerda que el perfil `release` usa `panic = "abort"` (capítulo 01): un pánico termina el proceso entero.

```rust,run
fn main() {
    // Esperado y recuperable: Result
    let parsed: Result<u32, _> = "dos".parse::<u32>();
    match parsed {
        Ok(n) => println!("cantidad: {n}"),
        Err(e) => println!("entrada inválida: {e}"),
    }

    // Un bug: un índice que no existe. Esto es un panic.
    let zonas = ["pista", "grada"];
    let i = 2;
    println!("{}", zonas.get(i).copied().unwrap_or("(no existe)")); // seguro
    // println!("{}", zonas[i]); // panic: index out of bounds
}
```

## Pruébalo tú

```bash
git switch feature/m04-errors
cargo test -p taquilla-domain error::
cargo run -p taquilla-domain --example load_catalog -- data/seed.json
cargo run -p taquilla-domain --example load_catalog -- no-existe.json; echo "código de salida: $?"
```

Experimentos:

1. Quita `#[from]` de `NotANumber` y compila: ¿qué línea falla y por qué?
2. Cambia `reserve` para que devuelva `Result<u32, String>` y escribe un test que distinga «aforo insuficiente» de «cantidad inválida». ¿Qué pierdes?
3. Escribe `let _ = validate_quantity(0);` y luego `validate_quantity(0);` sin `let _`. Compara los avisos.

## Comprueba lo que sabes

```quiz
? ¿Qué hace `?` sobre un `Err(e)` dentro de una función que devuelve `Result<T, MiError>`?
- [ ] Lanza una excepción con `e`
- [x] Devuelve `Err(MiError::from(e))` y termina la función
- [ ] Imprime el error y continúa
> `?` hace un retorno temprano y aplica `From::from` para convertir el error al tipo de la función.

? ¿Por qué una biblioteca no debería devolver `anyhow::Error`?
- [ ] Porque `anyhow` es más lento
- [x] Porque quien la usa no podría distinguir las causas con `match`
- [ ] Porque `anyhow` no funciona en bibliotecas
> `anyhow::Error` borra el tipo concreto. Está pensado para el final de la cadena (un binario), donde solo se informa.

? ¿Qué genera `#[from]` en una variante de un enum de `thiserror`?
- [x] Una implementación de `From<TipoOrigen>` para el enum
- [ ] Un constructor `from_str`
- [ ] Un `impl Display`
> La implementación de `From` es lo que permite que `?` convierta el error automáticamente. Además, el error envuelto queda disponible como `source()`.

? ¿Cuándo es correcto usar `panic!`?
- [ ] Cuando el usuario envía una cantidad negativa
- [ ] Cuando la base de datos no responde
- [x] Cuando se rompe un invariante que indica un bug del programa
> Los errores esperados (entrada inválida, red caída) son `Result`. `panic!` es para estados que no deberían poder ocurrir.

? ¿Qué diferencia hay entre `ok_or(x)` y `ok_or_else(|| x)`?
- [ ] Ninguna
- [x] `ok_or_else` solo construye `x` si el `Option` es `None`
- [ ] `ok_or_else` devuelve un `Option`
> El cierre se evalúa de forma perezosa: útil cuando construir el error cuesta (por ejemplo, reserva memoria).
```

## Autoevaluación

- [ ] Sé explicar qué hace `?` exactamente, incluida la llamada a `From::from`.
- [ ] Sé por qué una biblioteca no debería devolver `anyhow::Error`.
- [ ] Distingo error esperado (`Result`) de bug (`panic`).
- [ ] Todos los mensajes de error se entienden sin mirar el código.
- [ ] No queda ningún `unwrap()` fuera de tests en `taquilla-domain`.

## Trampas habituales

- Devolver `Box<dyn Error>` en una biblioteca: quien llama pierde la capacidad de distinguir causas.
- Un único `enum` gigante para todo el sistema: mejor uno por frontera (dominio, persistencia, API) con conversiones `From` entre ellos.
- Tragarse errores con `let _ = ...`.
- Usar `String` como tipo de error: no se puede hacer `match` fiable.

## Para profundizar

- *The Rust Programming Language*, capítulo 9.
- *Effective Rust*, ítems 3, 4 y 18.
- Documentación de [`thiserror`](https://docs.rs/thiserror) y [`anyhow`](https://docs.rs/anyhow).
- Rustlings: `error_handling`, `conversions`.

---

Anterior: [03 · Structs, enums y pattern matching](03-structs-enums-dominio.md) · [Índice](README.md) · Siguiente: [05 · Traits y genéricos](05-traits-genericos.md)
