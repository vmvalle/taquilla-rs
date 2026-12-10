# 02 · Ownership y borrowing

<!-- course: phase="A · Lenguaje" hours="8-10" summary="Quién es dueño de cada valor, cuándo se mueve y cuándo se presta: totales sin copias y pagos que no se pueden repetir." -->

**Rama:** `feature/m02-ownership` · **OpenSpec:** [`m02-ownership`](../../openspec/changes/archive/2026-12-10-m02-ownership/proposal.md) · **Plan original:** [módulo 02](../plan/02-ownership-borrowing.md)

## Qué vas a aprender

- Las tres reglas de *ownership* y qué ocurre en memoria con `let b = a;`.
- Qué es **mover** un valor, qué tipos se **copian** y por qué `clone()` no es la solución por defecto.
- Préstamos inmutables (`&T`) y mutables (`&mut T`), y la regla «muchos lectores o un escritor».
- *Slices*: `&[T]` y `&str`, y cómo elegir entre `String`, `&String` y `&str` en una firma.
- Qué expresan `fn f(self)`, `fn f(&self)` y `fn f(&mut self)`.

Este es el capítulo que más condiciona el resto del curso. Tómatelo con calma y ejecuta los ejemplos.

## Puente desde Java

| Java | Rust |
|------|------|
| Las variables de objeto son referencias compartidas y mutables | Un valor tiene **un único dueño**; los demás lo toman prestado |
| El GC libera cuando nadie referencia el objeto | El valor se libera (`Drop`) **justo** cuando su dueño sale de ámbito |
| Pasar un objeto a un método comparte la referencia | Pasar por valor **mueve** la propiedad; el original deja de ser válido |
| `final` impide reasignar la variable | Inmutable por defecto; `&T` impide mutar a través de la referencia |
| `ConcurrentModificationException` en ejecución | Error de compilación: no se puede mutar mientras hay lectores |
| `String` inmutable que comparte buffers | `String` (dueño, puede crecer) frente a `&str` (vista prestada) |
| `try-with-resources` y `close()` | `Drop`: cualquier valor libera sus recursos al salir de ámbito |

## El problema que resuelve el *ownership*

Todo programa tiene que decidir **cuándo se libera la memoria** que ya no usa. Hay tres formas de hacerlo:

| Forma | Lenguajes | Quién decide | Precio |
|-------|-----------|--------------|--------|
| Manual | C, C++ | Quien programa, con `free` o `delete` | Olvidos (fugas), liberar dos veces, usar memoria ya liberada |
| Recolector de basura | Java, Go, C# | Un proceso en ejecución que busca objetos sin referencias | Pausas, más memoria y no saber cuándo se libera |
| *Ownership* | Rust | El compilador, con reglas que se comprueban al compilar | Hay que aprender las reglas |

Rust consigue la seguridad de Java sin recolector. A cambio, el compilador necesita saber en cada línea **de quién es** cada valor. A eso se dedica este capítulo.

### Pila y montón

En Java casi no hace falta pensar en esto: los objetos viven en el montón (*heap*), las variables guardan referencias y el GC se ocupa. En Rust la distinción se ve en el código.

| | Pila (*stack*) | Montón (*heap*) |
|-|----------------|-----------------|
| Qué guarda | Valores de tamaño fijo y conocido al compilar: `u32`, `bool`, una tupla, un `struct` de números | Datos cuyo tamaño cambia o no se conoce al compilar: el texto de un `String`, los elementos de un `Vec` |
| Reservar y liberar | Gratis: mover un puntero al entrar y salir de la función | Hay que pedir memoria y devolverla |
| En Java | Primitivos y referencias locales | Todos los objetos |
| En Rust | **Todo, por defecto**, también los `struct` | Solo lo que lo pide: `String`, `Vec`, `Box`, `HashMap`... |

Un `String` vive en los dos sitios: en la pila hay una cabecera pequeña (dónde está el texto, cuánto mide y cuánto cabe) y en el montón, el texto. El **dueño** es la variable que tiene la cabecera, y cuando esa variable desaparece, se libera el texto.

### Ámbito

Un **ámbito** (*scope*) es el tramo de código entre `{` y `}` donde una variable existe. Es lo mismo que en Java, pero en Rust el final del ámbito es además el momento en que se libera el valor:

```rust,run
fn main() {
    let venue = String::from("Teatro Real"); // `venue` es el dueño del texto
    {
        let zone = String::from("palco");    // `zone` solo existe en este bloque
        println!("{venue} / {zone}");
    }                                        // aquí se libera "palco"
    println!("{venue}");
}                                            // aquí se libera "Teatro Real"
```

## Las tres reglas

1. Cada valor tiene **un dueño** (una variable, un campo, un elemento de un `Vec`...).
2. Solo hay **un dueño a la vez**.
3. Cuando el dueño sale de ámbito, el valor **se libera**.

No hay recolector de basura ni conteo de referencias implícito: el compilador sabe, en cada línea, quién es el dueño de cada cosa, y coloca la liberación en el punto exacto.

> [!IMPORTANT]
> **Liberación determinista (`Drop`).** En Java nunca sabes cuándo el GC recogerá un objeto, y por eso existen `try-with-resources` y `close()`. En Rust, *todo* valor se libera en el instante en que su dueño sale de ámbito, en orden inverso a su creación. Un fichero se cierra, un cerrojo se suelta y una conexión vuelve al pool sin que escribas nada. Este patrón se llama RAII y lo usarás constantemente (por ejemplo, con los `MutexGuard` del capítulo 08 y las transacciones de SQLx del 11).

## Mover y copiar

¿Qué ocurre con `let b = a;`? Depende del tipo:

```rust,run
fn main() {
    let a: i32 = 7;
    let b = a;              // i32 es `Copy`: se copian 4 bytes
    println!("{a} {b}");    // ambos válidos

    let s = String::from("pista");
    let t = s;              // String no es `Copy`: se MUEVE
    println!("{t}");
    // println!("{s}");     // error[E0382]: borrow of moved value: `s`
}
```

Un `String` son tres palabras en la pila (puntero al montón, longitud y capacidad) más los bytes del texto en el montón. Moverlo copia **solo las tres palabras** y deja inválido el original, de modo que nunca hay dos dueños del mismo buffer y nunca se libera dos veces.

```mermaid
flowchart LR
    subgraph pila
      s["s (inválido tras mover)"]
      t["t: ptr · len 5 · cap 5"]
    end
    subgraph montón
      h["p i s t a"]
    end
    t --> h
    s -. movido .-> t
```

Los tipos `Copy` son los que se pueden duplicar copiando bits sin riesgo: enteros, `bool`, `char`, `f64` y tuplas o *structs* formados solo por ellos (si lo declaras con `#[derive(Clone, Copy)]`). Nuestro `BookingId` deriva `Copy` porque solo envolvía un `u64` (desde el capítulo 05 envuelve un `Uuid` de 16 bytes, que también es `Copy`).

> [!IMPORTANT]
> **El movimiento no existe en Java.** Java siempre copia la *referencia* y el objeto queda compartido. En Rust, asignar o pasar por valor transfiere la propiedad. El compilador rastrea los movimientos, y usar un valor movido es un error de compilación (`E0382`), nunca un fallo en ejecución.

`clone()` hace una copia profunda explícita (reserva memoria y copia el texto). Es útil, pero si aparece «para que compile», normalmente esconde un problema de diseño: casi siempre bastaba con prestar.

## Préstamos: `&T` y `&mut T`

Un préstamo (*borrow*) es una referencia temporal a un valor que sigue teniendo su dueño. Las reglas:

- Puede haber **muchos préstamos inmutables** (`&T`) a la vez, **o** **uno solo mutable** (`&mut T`). Nunca ambos.
- Un préstamo no puede **sobrevivir** al valor al que apunta.

```compare
--- java
List<String> zonas = new ArrayList<>(List.of("pista", "grada"));
for (String z : zonas) {
    if (z.equals("pista")) {
        zonas.add("vip");   // compila; explota en ejecución con
    }                       // ConcurrentModificationException
}
--- rust
let mut zonas = vec![String::from("pista"), String::from("grada")];
for z in &zonas {            // préstamo inmutable durante el bucle
    if z == "pista" {
        zonas.push("vip".into()); // error[E0502]: no se puede tomar
    }                             // prestado como mutable mientras hay lectores
}
```

La regla se parece a un cerrojo de lectura y escritura (`ReadWriteLock`), pero se comprueba al compilar y no cuesta nada en ejecución:

```mermaid
flowchart TB
    owner["Dueño<br/>let mut lines = vec![...]"]
    owner --> choice{"¿Qué préstamos<br/>hay vivos?"}
    choice -->|"solo lectura"| shared["&lines · &lines · &lines<br/>tantos lectores como quieras"]
    choice -->|"escritura"| unique["&mut lines<br/>uno solo, y ningún lector"]
    shared -.->|"cuando se usa el último"| owner
    unique -.->|"cuando se deja de usar"| owner
```

Un préstamo no dura hasta la llave de cierre, sino hasta **la última línea donde se usa**. Por eso este código compila: cuando llega el `push`, `first` ya no se usa más.

```rust,run
fn main() {
    let mut seats = vec![1, 2, 3];
    let first = &seats[0];      // préstamo de lectura
    println!("{first}");        // último uso de `first`
    seats.push(4);              // ya no hay lectores: se puede escribir
    println!("{seats:?}");
}
```

Las tres formas de pasar un valor a una función resumen todo el capítulo:

| Firma | Qué recibe la función | El llamante, después | Se llama con |
|-------|-----------------------|----------------------|--------------|
| `fn f(v: Vec<u32>)` | La propiedad: el valor es suyo | Ya no puede usar el valor | `f(v)` |
| `fn f(v: &Vec<u32>)` | Un préstamo de lectura | Lo sigue teniendo, intacto | `f(&v)` |
| `fn f(v: &mut Vec<u32>)` | Un préstamo de escritura | Lo sigue teniendo, quizá modificado | `f(&mut v)` |

Fíjate en que el préstamo se escribe **también al llamar** (`f(&v)`): quien lee el código ve qué funciones pueden modificar sus datos sin abrir su definición.

### Cómo leer un error del *borrow checker*

El compilador que hace cumplir estas reglas se llama *borrow checker*, y sus errores siguen siempre el mismo esquema. Este es el de usar un valor después de moverlo:

```text
error[E0382]: borrow of moved value: `title`
 --> src/main.rs:4:15
  |
2 |     let title = String::from("Hamlet");
  |         ----- move occurs because `title` has type `String`, which does not implement the `Copy` trait
3 |     let moved = title;
  |                 ----- value moved here
4 |     println!("{title}");
  |               ^^^^^^^ value borrowed here after move
  |
help: consider cloning the value if the performance cost is acceptable
```

1. **El código** (`E0382`) identifica el tipo de error. `rustc --explain E0382` lo explica con ejemplos.
2. **Las flechas** cuentan la historia en orden: dónde nació el valor, dónde se movió y dónde se intenta usar.
3. **`help`** propone un arreglo. Suele compilar, pero no siempre es el mejor: aquí sugiere `clone()` cuando quizá bastaba con prestar (`let moved = &title;`).

El *borrow checker* no es un adorno: esta misma regla es la que, en el capítulo 12, impide las *data races* entre hilos.

## Slices: vistas prestadas

Un *slice* `&[T]` es una vista prestada de una secuencia contigua: un puntero y una longitud. `&str` es lo mismo para texto UTF-8.

El cálculo del total de una reserva es el primer ejemplo de Taquilla. `total_cents` recibe `&[BookingLine]`:

```rust
pub fn total_cents(lines: &[BookingLine]) -> u64 {
    lines
        .iter()
        .map(|line| u64::from(line.quantity) * line.unit_price_cents)
        .sum()
}
```

- No copia las líneas: solo las lee a través del préstamo.
- Acepta un `&Vec<BookingLine>` (se convierte solo en `&[BookingLine]`), un array o un subrango como `&lines[1..]` sin cambiar la firma. Lo comprueba el test [`total_of_a_sub_slice`](../../crates/domain/src/booking.rs#L294-L298 "fn total_of_a_sub_slice").
- `iter().map(...).sum()` no crea colecciones intermedias. Los iteradores se ven a fondo en el capítulo 06.

> [!TIP]
> Regla para parámetros: pide `&str` en lugar de `&String` y `&[T]` en lugar de `&Vec<T>`. Son más generales (aceptan literales, arrays y subrangos) y no cuestan nada.

> [!WARNING]
> `u64::from(line.quantity) * line.unit_price_cents` puede desbordar con cantidades absurdas. En modo *debug* Rust detecta el desbordamiento y hace `panic`; en *release* el valor da la vuelta en silencio.

> [!NOTE]
> **Así evolucionó.** En el capítulo 05 los céntimos pasaron a ser un tipo `Money` con aritmética comprobada, y la función se llama ahora [`total`](../../crates/domain/src/booking.rs#L20-L43 "pub fn total"): devuelve `Option<Money>` y usa `try_fold` para detenerse en el primer desbordamiento. La idea de este capítulo no cambia: sigue recibiendo un *slice* prestado. Los enlaces al código muestran siempre la versión actual; los bloques de código de este capítulo, la versión del módulo 02.

## `String`, `&String` y `&str`

| Tipo | Qué es | Cuándo usarlo |
|------|--------|---------------|
| `String` | Dueño de un buffer en el montón que puede crecer | Campos de structs, valores que devuelves y que deben vivir más que la entrada |
| `&str` | Vista prestada de texto (puntero y longitud) | Parámetros que solo leen texto; literales (`&'static str`) |
| `&String` | Préstamo de un `String` concreto | Casi nunca: `&str` es más general |

Los dos ayudantes de [`text.rs`](../../crates/domain/src/text.rs) ilustran la decisión:

- [`normalize_code`](../../crates/domain/src/text.rs#L3-L19 "pub fn normalize_code") **recibe `&str` y devuelve `String`**: solo necesita leer la entrada, pero el resultado es texto nuevo que debe sobrevivir a ella. `trim()` devuelve un subslice sin copiar, y `to_uppercase()` reserva memoria exactamente una vez.
- [`first_word`](../../crates/domain/src/text.rs#L21-L41 "pub fn first_word") **recibe `&str` y devuelve `&str`**: el resultado es un trozo de la entrada, sin copiar nada. El test [`first_word_borrows_from_the_input`](../../crates/domain/src/text.rs#L67-L75 "fn first_word_borrows_from_the_input") demuestra que la palabra apunta dentro del buffer original.

¿Por qué `first_word` no necesita anotar *lifetimes*? Porque solo hay una referencia de entrada, y las reglas de **elisión** deducen que la salida toma prestado de ella. La firma completa sería `fn first_word<'a>(text: &'a str) -> &'a str`: «el resultado vive como mucho lo que viva `text`». Los *lifetimes* se estudian en el capítulo 08.

> [!IMPORTANT]
> **Una referencia lleva su vida en el tipo.** En Java, `substring` devuelve un objeto independiente que el GC mantiene vivo. En Rust, `&text[..end]` es una vista que el compilador ata a `text`: si `text` se libera, la vista no puede usarse. Es seguridad de memoria sin coste en ejecución.

## `self`, `&self` y `&mut self`

El primer parámetro de un método dice qué hace con el objeto:

| Firma | Significado | Equivalente mental en Java |
|-------|-------------|-----------------------------|
| `fn f(&self)` | Lee el objeto | Un *getter* |
| `fn f(&mut self)` | Modifica el objeto | Un *setter* |
| `fn f(self)` | **Consume** el objeto: deja de existir para quien llama | No existe |

Taquilla usa el último para que una reserva pendiente no se pueda pagar dos veces. [`PendingBooking::pay`](../../crates/domain/src/booking.rs#L67-L92 "pub fn pay") recibe `self` por valor y devuelve un [`PaidBooking`](../../crates/domain/src/booking.rs#L54-L64 "pub struct PaidBooking") distinto:

```rust
impl PendingBooking {
    pub fn pay(self) -> PaidBooking {
        let total_cents = total_cents(&self.lines);
        PaidBooking { id: self.id, lines: self.lines, total_cents }
    }
}
```

Tras `let paid = pending.pay();`, usar `pending` no compila. Pruébalo:

```rust,compile_fail
struct PendingBooking { id: u64 }
struct PaidBooking { id: u64 }

impl PendingBooking {
    fn pay(self) -> PaidBooking { PaidBooking { id: self.id } }
}

fn main() {
    let pending = PendingBooking { id: 7 };
    let paid = pending.pay();
    let again = pending.pay(); // error[E0382]: use of moved value: `pending`
    println!("{} {}", paid.id, again.id);
}
```

Desde el capítulo 05, `pay` devuelve `Result<PaidBooking, BookingError>` porque el total puede desbordar; el movimiento de `self` es idéntico.

Un detalle de rendimiento: `lines: self.lines` **mueve** el `Vec` al nuevo struct. El buffer de líneas del montón es exactamente el mismo; lo verifica el test [`pay_keeps_id_and_lines`](../../crates/domain/src/booking.rs#L396-L411 "fn pay_keeps_id_and_lines") comparando punteros.

> [!IMPORTANT]
> **Transiciones de estado que el compilador hace cumplir.** Consumir `self` convierte un error de lógica («pagar dos veces») en un error de compilación. Es el germen del patrón *typestate*, que exploraremos en el capítulo 03. En Java tendrías que comprobar un campo `estado` en ejecución y lanzar una excepción.

## Errores provocados a propósito

El plan pide provocar tres errores del compilador y explicarlos. Están en el anexo [Errores de ownership provocados a propósito](errores-ownership.md), con el mensaje real de `rustc` y el arreglo. Ese anexo se incluye como documentación del crate con [`#[doc = include_str!(...)]`](../../crates/domain/src/lib.rs#L60-L63 "pub mod ownership_errors"), así que `cargo test` comprueba que cada ejemplo sigue fallando con su código de error (`compile_fail,E0382`...). Documentación que no puede mentir.

## Pruébalo tú

```bash
git switch feature/m02-ownership
cargo test -p taquilla-domain                 # tests, doctests y errores provocados
cargo test -p taquilla-domain -- --nocapture pay
cargo doc -p taquilla-domain --open           # mira el módulo ownership_errors
```

Experimentos:

1. Cambia `total_cents(lines: &[BookingLine])` por `total_cents(lines: Vec<BookingLine>)` y lee los errores en `pay` y en los tests. ¿Cuántos sitios tendrías que cambiar a `.clone()`?
2. Quita `Copy` de `BookingId` y compila: ¿qué cambia en `pay`? (Pista: nada, porque `self.id` se mueve dentro del nuevo struct y `self` ya no se usa después).
3. En `first_word`, cambia el tipo de retorno a `String` y piensa qué coste añade.

## Comprueba lo que sabes

```quiz
? Tras `let t = s;` con `s: String`, ¿qué se copia en memoria?
- [ ] Todo el texto, para que ambas variables sean independientes
- [x] Solo el puntero, la longitud y la capacidad; `s` deja de ser válida
- [ ] Nada: `t` es una referencia a `s`
> Mover copia las tres palabras de la pila y transfiere la propiedad del buffer. Así nunca hay dos dueños ni doble liberación.

? ¿Qué firma es la más adecuada para una función que cuenta las vocales de un texto?
- [ ] `fn vowels(text: String) -> usize`
- [ ] `fn vowels(text: &String) -> usize`
- [x] `fn vowels(text: &str) -> usize`
> Solo lee, así que debe tomar prestado. `&str` acepta literales, `&String` y subslices; `String` obligaría al llamante a ceder o clonar su texto.

? ¿Cuál de estas combinaciones de préstamos sobre el mismo `Vec` permite el compilador al mismo tiempo?
- [x] Tres `&v`
- [ ] Un `&v` y un `&mut v`
- [ ] Dos `&mut v`
> Muchos lectores o un solo escritor. Cualquier mezcla con un `&mut` vivo es un error.

? ¿Qué expresa `fn pay(self) -> PaidBooking`?
- [ ] Que `pay` modifica la reserva en su sitio
- [x] Que `pay` consume la reserva: quien llama ya no puede usarla
- [ ] Que `pay` recibe una copia de la reserva
> `self` por valor mueve el objeto dentro del método. Por eso no se puede pagar dos veces.

? ¿Cuándo se libera la memoria de un `String` local que no se ha movido?
- [ ] Cuando pase el recolector de basura
- [x] Al final del bloque en el que se declaró
- [ ] Al terminar el programa
> El dueño sale de ámbito al cerrar el bloque y `Drop` se ejecuta en ese instante. Es determinista.
```

## Autoevaluación

- [ ] Sé explicar qué ocurre en memoria con `let b = a;` según `a` sea `i32` o `String`.
- [ ] Sé cuándo usar `.clone()` y por qué no es la solución por defecto.
- [ ] Distingo `&str`, `String` y `&String`, y elijo el tipo correcto para cada parámetro.
- [ ] Sé por qué `fn f(self)` y `fn f(&self)` expresan intenciones distintas.
- [ ] Puedo leer un error del *borrow checker* y localizar el préstamo en conflicto.

## Trampas habituales

- Resolver todo con `.clone()`: compila, pero oculta el problema de diseño.
- Pedir `String` en parámetros cuando basta `&str`.
- Pelear contra el *borrow checker* en vez de reestructurar: si necesitas mutar y leer a la vez, suele sobrar un paso intermedio.
- Pensar que `&` es «un puntero como en Java»: es un préstamo con reglas, no una referencia libre.

## Para profundizar

- *The Rust Programming Language*, capítulos 3 y 4. La [versión interactiva de Brown](https://rust-book.cs.brown.edu) dibuja la memoria paso a paso.
- *Effective Rust*, ítem 8 (tipos de referencia y puntero).
- Rustlings: `move_semantics`, `primitive_types`, `strings`.

---

Anterior: [01 · Entorno y Cargo](01-entorno-cargo.md) · [Índice](README.md) · Siguiente: [03 · Structs, enums y pattern matching](03-structs-enums-dominio.md)
