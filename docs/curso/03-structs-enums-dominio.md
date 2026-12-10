# 03 · Structs, enums y pattern matching

<!-- course: phase="A · Lenguaje" hours="6-8" summary="Tipos algebraicos y match exhaustivo: el modelo de espectáculos y la máquina de estados de la reserva." -->

**Rama:** `feature/m03-domain-model` · **OpenSpec:** [`m03-domain-model`](../../openspec/changes/archive/2026-12-10-m03-domain-model/proposal.md) · **Plan original:** [módulo 03](../plan/03-structs-enums-dominio.md)

## Qué vas a aprender

- Modelar datos con `struct` y comportamiento con bloques `impl`.
- Qué hace `#[derive(...)]` y cuándo **no** se puede derivar un trait.
- Enums que **llevan datos** (tipos algebraicos) y por qué evitan estados imposibles.
- `match` exhaustivo, `if let`, `let ... else` y `matches!`.
- `Option<T>` en lugar de `null`.
- La máquina de estados de la reserva de dos formas: con un enum (comprobación en ejecución) y con *typestate* (comprobación en compilación).

## Puente desde Java

| Java | Rust |
|------|------|
| `record` | `struct` con campos y `#[derive(...)]` |
| `enum` simple | `enum` sin datos |
| `sealed interface` + `record`s que la implementan | `enum` con variantes que llevan datos |
| `switch` con *pattern matching* (Java 21) | `match`, **siempre exhaustivo** |
| `null` | `Option<T>`: la ausencia se ve en el tipo |
| `equals`, `hashCode`, `toString` | `#[derive(PartialEq, Eq, Hash, Debug)]` |
| Constructores | Funciones asociadas, por convención `new` |
| Métodos de instancia | Funciones en un bloque `impl` con `self`, `&self` o `&mut self` |

## Modelar con tipos: «y» frente a «o»

Todo modelo de datos combina dos ideas, y Rust tiene una construcción para cada una:

| Idea | Se lee | En Rust | En Java |
|------|--------|---------|---------|
| Tipo **producto** | Un espectáculo tiene título **y** recinto **y** tipo | `struct` | `class`, `record` |
| Tipo **suma** | Un aforo es general **o** por zonas **o** por butacas | `enum` con datos | `sealed interface` con un `record` por caso |

«Tipos algebraicos» es el nombre de esta pareja. Lo que cambia respecto a Java es el peso de cada una: en Java casi todo se modela con clases, y los casos alternativos se resuelven con herencia, con campos que valen `null` o con un campo `tipo`. En Rust el `enum` con datos es una herramienta de primera fila, y el compilador comprueba que tratas todos los casos.

```mermaid
flowchart LR
    subgraph producto ["struct Show: todos los campos a la vez"]
        direction TB
        t["title: String"]
        v["venue: String"]
        k["kind: ShowKind"]
    end
    subgraph suma ["enum Capacity: exactamente una variante"]
        direction TB
        g["General { capacity }"]
        z["Zones(Vec&lt;Zone&gt;)"]
        s["Seats(Vec&lt;Seat&gt;)"]
    end
```

La regla de diseño que sale de aquí se repite en todo el curso: **haz que los estados imposibles no se puedan escribir**. Si una reserva cancelada tiene motivo y una pendiente tiene fecha de caducidad, un `struct` con los dos campos opcionales permite una reserva con ambos o con ninguno. Un `enum` no.

Este capítulo usa además tres piezas que se explican a fondo más adelante. Para leerlo basta con esto:

| Lo que verás | Léelo como | Capítulo |
|--------------|------------|----------|
| `TypedBooking<S>` | «Una reserva parametrizada por su estado `S`», igual que `List<T>` | 05 |
| `impl Into<String>` | «Cualquier valor convertible en `String`»: un `&str` o un `String` | 05 |
| `Result<(), InvalidTransition>` | «O sale bien, sin nada que devolver, o falla con ese error» | 04 |

## Structs y `derive`

Los tipos del catálogo viven en [`show.rs`](../../crates/domain/src/show.rs). [`Show`](../../crates/domain/src/show.rs#L154-L175 "pub struct Show") es un struct con nombre de campos, como un `record`:

```compare
--- java
public record Show(String title, ShowKind kind,
                   String city, String venue) {}
// equals, hashCode y toString generados
--- rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    pub title: String,
    pub kind: ShowKind,
    pub city: String,
    pub venue: String,
}
```

> [!NOTE]
> **Así evolucionó.** En el [capítulo 06](06-colecciones-serde.md) `Show` gana un identificador, una descripción opcional, sus sesiones y los derivados `Serialize`/`Deserialize` para leerse desde JSON. En el [capítulo 12](12-concurrencia-reservas.md) cada `Session` gana un precio base (`price`) para cobrar las reservas. El enlace de arriba apunta siempre a la versión actual.

`#[derive(...)]` genera implementaciones de traits estándar en compilación. Los más habituales:

| Trait | Qué aporta | Equivalente en Java |
|-------|------------|---------------------|
| `Debug` | Formato `{:?}` para depurar | `toString()` |
| `Clone` | `.clone()`: copia profunda explícita | `clone()` (sin sus problemas) |
| `Copy` | Copia implícita bit a bit al asignar | Tipos primitivos |
| `PartialEq`, `Eq` | `==` | `equals()` |
| `Hash` | Clave de `HashMap`/`HashSet` | `hashCode()` |
| `PartialOrd`, `Ord` | `<`, `>`, ordenar | `Comparable` |

No siempre se puede derivar:

- `Copy` exige que **todos** los campos sean `Copy`. [`Seat`](../../crates/domain/src/show.rs#L68-L80 "pub struct Seat") (dos `u8`) lo es; `Show` no, porque `String` gestiona memoria del montón y copiarlo bit a bit produciría dos dueños.
- `Eq` exige igualdad total. Un struct con un `f64` solo puede ser `PartialEq`, porque `NaN != NaN`.

```rust,compile_fail
#[derive(Clone, Copy)]
struct Show {
    title: String, // error[E0204]: the trait `Copy` cannot be implemented for this type
}
fn main() {}
```

> [!TIP]
> No derives `Clone` «por si acaso» en tipos grandes: cada `.clone()` es una copia profunda escondida. Taquilla deriva `Copy` solo en tipos diminutos (`ShowKind`, `Seat`, `BookingId`). El test [`seat_is_two_bytes`](../../crates/domain/src/show.rs#L233-L236 "fn seat_is_two_bytes") lo confirma.

## Enums con datos

[`ShowKind`](../../crates/domain/src/show.rs#L12-L23 "pub enum ShowKind") es un enum clásico, sin datos. Pero los enums de Rust pueden llevar datos distintos en cada variante. El aforo de un concierto (zonas), de un cine (butacas) y de un partido (general) conviven en un único tipo, [`Capacity`](../../crates/domain/src/show.rs#L94-L116 "pub enum Capacity"):

```rust
pub enum Capacity {
    General { capacity: u32 },
    Zones(Vec<Zone>),
    Seats(Vec<Seat>),
}
```

```compare
--- java
public sealed interface Capacity
    permits General, Zones, Seats {}
public record General(int capacity) implements Capacity {}
public record Zones(List<Zone> zones) implements Capacity {}
public record Seats(List<Seat> seats) implements Capacity {}
--- rust
pub enum Capacity {
    General { capacity: u32 },
    Zones(Vec<Zone>),
    Seats(Vec<Seat>),
}
// Un solo tipo, sin herencia ni objetos separados en el montón:
// ocupa lo que su variante más grande más una pequeña etiqueta.
```

> [!IMPORTANT]
> **Tipos algebraicos sin herencia.** Un `enum` de Rust no es una jerarquía de clases: es un valor que *es* exactamente una de sus variantes, con su etiqueta y sus datos juntos en memoria. No hay `instanceof`, ni objetos separados en el montón, ni puntero a una *vtable*. El compilador conoce todas las variantes y te obliga a tratarlas.

## `match` exhaustivo

[`Capacity::total`](../../crates/domain/src/show.rs#L119-L140 "pub fn total") calcula el aforo con un `match`:

```rust
pub fn total(&self) -> u32 {
    match self {
        Capacity::General { capacity } => *capacity,
        Capacity::Zones(zones) => zones.iter().map(|z| z.capacity).sum(),
        Capacity::Seats(seats) => u32::try_from(seats.len()).unwrap_or(u32::MAX),
    }
}
```

- Si mañana añades `Capacity::Mixed`, este `match` deja de compilar hasta que trates la nueva variante. Esa es la gran ventaja; por eso conviene **no** escribir `_ =>` cuando hay pocas variantes.
- `match self` sobre un `&Capacity` no mueve nada: los patrones enlazan **referencias** (`capacity: &u32`, `zones: &Vec<Zone>`). Por eso hace falta `*capacity` para obtener el `u32`.
- `u32::try_from(seats.len())` convierte un `usize` sin truncar en silencio. Clippy (en modo `pedantic`) rechaza el `as u32` del plan original por ese motivo.

Prueba a dejar una variante sin tratar:

```rust,compile_fail
enum Capacity { General(u32), Zones(Vec<u32>), Seats(usize) }

fn total(c: &Capacity) -> u32 {
    match c {
        Capacity::General(n) => *n,
        Capacity::Zones(z) => z.iter().sum(),
        // error[E0004]: non-exhaustive patterns: `&Capacity::Seats(_)` not covered
    }
}
fn main() {}
```

### `if let`, `let ... else` y `matches!`

Cuando solo interesa una variante, `match` es demasiado largo:

- [`Capacity::zone`](../../crates/domain/src/show.rs#L142-L151 "pub fn zone") usa **`let ... else`**: si el aforo no es por zonas, sale pronto con `None`; si lo es, `zones` queda disponible en el resto de la función.
- [`Booking::is_overdue`](../../crates/domain/src/booking.rs#L219-L224 "pub fn is_overdue") usa **`matches!`** con una guarda (`if expires_at <= now`): devuelve `bool` sin escribir el `match` completo.
- `if let Some(z) = capacity.zone("floor") { ... }` ejecuta el bloque solo si hay valor.

## `Option<T>`: adiós a `null`

`Capacity::zone` devuelve `Option<&Zone>`: `Some(&zone)` o `None`. El tipo obliga a quien llama a decidir qué hacer con la ausencia; no hay `NullPointerException` posible.

```rust,run
#[derive(Debug)]
struct Zone { name: &'static str, capacity: u32 }

fn find<'a>(zones: &'a [Zone], name: &str) -> Option<&'a Zone> {
    zones.iter().find(|z| z.name == name)
}

fn main() {
    let zones = [Zone { name: "floor", capacity: 800 }, Zone { name: "stand", capacity: 1200 }];
    // `map` transforma el valor si existe; `unwrap_or` da un valor por defecto.
    let vip = find(&zones, "vip").map(|z| z.capacity).unwrap_or(0);
    println!("floor: {:?}", find(&zones, "floor"));
    println!("plazas vip: {vip}");
}
```

> [!IMPORTANT]
> **`Option` no es `Optional`.** En Java, `Optional` es una clase más (que puede ser `null`) y se desaconseja en campos y parámetros. En Rust no existe `null` para referencias: `Option<&T>` es la *única* forma de expresar «quizá no hay valor», y el compilador la optimiza para que ocupe lo mismo que un puntero normal (usa el valor 0 como `None`).

## La máquina de estados de la reserva

El ciclo de vida está en [`BookingStatus`](../../crates/domain/src/booking.rs#L95-L119 "pub enum BookingStatus"). Cada estado lleva exactamente los datos que tienen sentido en él: solo una reserva pendiente tiene fecha de caducidad y solo una cancelada tiene motivo.

| Desde | Hacia |
|-------|-------|
| `Pending` | `Paid`, `Expired`, `Cancelled` |
| `Paid` | `Issued`, `Cancelled` (reembolso) |
| `Issued`, `Expired`, `Cancelled` | ninguna (terminales) |

La misma tabla, como diagrama. Entre corchetes, el dato que lleva cada estado:

```mermaid
stateDiagram-v2
    [*] --> Pending: se reservan las plazas
    Pending --> Paid: pago confirmado
    Pending --> Expired: venció el plazo
    Pending --> Cancelled: cancelación
    Paid --> Issued: se emiten las entradas
    Paid --> Cancelled: reembolso
    Issued --> [*]
    Expired --> [*]
    Cancelled --> [*]
    note right of Pending: [expires_at]
    note right of Issued: [tickets]
    note left of Cancelled: [reason]
```

La tabla vive en un único sitio, [`can_become`](../../crates/domain/src/booking.rs#L161-L176 "const fn can_become"), como un `matches!` sobre la pareja `(estado actual, estado siguiente)`. Los métodos públicos ([`mark_paid`](../../crates/domain/src/booking.rs#L226-L232 "pub fn mark_paid"), `expire`, `cancel`, `mark_issued`) delegan en [`transition`](../../crates/domain/src/booking.rs#L260-L264 "fn transition"), que devuelve `Result<(), InvalidTransition>`.

Decisiones que merece la pena mirar:

- El campo `status` de [`Booking`](../../crates/domain/src/booking.rs#L189-L200 "pub struct Booking {") es **privado**. Desde fuera del módulo solo se puede leer con [`status()`](../../crates/domain/src/booking.rs#L213-L217 "pub fn status") y cambiar con las transiciones. Un estado inválido no se puede escribir a mano. (La visibilidad se estudia en el capítulo 07).
- [`InvalidTransition`](../../crates/domain/src/booking.rs#L179-L187 "pub struct InvalidTransition") guarda los nombres como `&'static str` obtenidos de [`BookingStatus::name`](../../crates/domain/src/booking.rs#L122-L133 "pub const fn name"). El plan original usaba `format!("{:?}", estado)`, que reserva memoria en cada error; los literales cuestan cero.
- `cancel(reason: impl Into<String>)` acepta tanto `&str` como `String`. Si quien llama ya tiene un `String`, se mueve sin copiar.
- `is_overdue(now)` recibe la hora como parámetro en lugar de llamar a `Utc::now()`. Los tests controlan el reloj, y además el dominio no depende del reloj del sistema: `chrono` se usa [sin la característica `clock`](../../Cargo.toml#L26-L77 "chrono = ").

El test [`transition_table`](../../crates/domain/src/booking.rs#L321-L363 "fn transition_table") recorre las 25 celdas de la tabla (5 estados de origen por 5 de destino) y comprueba también que, tras un error, el estado no cambia.

## La alternativa: *typestate*

El enum comprueba las transiciones **en ejecución**. Con *typestate*, el estado es parte del tipo y una transición inválida **no existe** como método. Está en [`typestate.rs`](../../crates/domain/src/typestate.rs):

- Cada estado es un struct: [`Pending`](../../crates/domain/src/typestate.rs#L35-L40 "pub struct Pending"), [`Paid`](../../crates/domain/src/typestate.rs#L42-L44 "pub struct Paid")...
- [`TypedBooking<S>`](../../crates/domain/src/typestate.rs#L75-L83 "pub struct TypedBooking") es genérico en su estado.
- [`impl TypedBooking<Pending>`](../../crates/domain/src/typestate.rs#L102-L132 "impl TypedBooking<Pending>") ofrece `pay`, `expire` y `cancel`; [`impl TypedBooking<Paid>`](../../crates/domain/src/typestate.rs#L134-L148 "impl TypedBooking<Paid>") ofrece `issue` y `refund`. Llamar a `issue` sobre una reserva pendiente es un error de compilación (`E0599`), verificado con un doctest `compile_fail`.

```rust,compile_fail
struct Pending;
struct Paid;
struct Booking<S> { id: u64, state: S }

impl Booking<Pending> {
    fn pay(self) -> Booking<Paid> { Booking { id: self.id, state: Paid } }
}
impl Booking<Paid> {
    fn issue(self) -> u64 { self.id }
}

fn main() {
    let b = Booking { id: 1, state: Pending };
    b.issue(); // error[E0599]: no method named `issue` found for struct `Booking<Pending>`
}
```

> [!IMPORTANT]
> **Tipos de tamaño cero y traits sellados.** `Paid` y `Expired` no tienen campos: ocupan **0 bytes** y desaparecen del binario, como comprueba el test [`marker_states_cost_no_memory`](../../crates/domain/src/typestate.rs#L182-L190 "fn marker_states_cost_no_memory"). Java no tiene tipos de tamaño cero: todo objeto tiene cabecera. Además, el trait [`State`](../../crates/domain/src/typestate.rs#L32-L33 "pub trait State") depende de un trait privado `Sealed`, así que nadie fuera del crate puede inventar estados nuevos; es el equivalente de `sealed ... permits`, conseguido con visibilidad.

¿Cuándo usar cada uno?

| Enum `BookingStatus` | Typestate `TypedBooking<S>` |
|----------------------|-----------------------------|
| El estado llega de fuera (una fila de la base de datos, un evento) | Un fragmento de código conduce todo el flujo |
| Reservas en distintos estados en la misma colección | Cada valor tiene un estado fijo en cada punto del código |
| Error en ejecución (`Result`) | Error en compilación |
| Lo usarán `booking` y la base de datos (capítulos 11-15) | Útil en *builders* y protocolos |

Taquilla usará el enum en los servicios, porque el estado se lee de Postgres. El `PendingBooking::pay` del capítulo 02 era ya un *typestate* de dos estados.

## Un ejemplo ejecutable

[`examples/domain_demo.rs`](../../crates/domain/examples/domain_demo.rs) crea un concierto por zonas, un cine con butacas numeradas y un partido con aforo general, e imprime su capacidad:

```bash
cargo run -p taquilla-domain --example domain_demo
```

```text
Noche de jazz      Concert in Madrid (Sala Clamores): 550 places, 2 zones
Estreno: El viaje  Cinema in Valencia (Cines Lys, sala 3): 112 places, numbered seats
Final de copa      Sports in Sevilla (Estadio La Cartuja): 57000 places, general admission
```

Fíjate en cómo se generan las 112 butacas: dos rangos anidados con `flat_map` y `move`, sin bucles ni índices.

## Pruébalo tú

```bash
git switch feature/m03-domain-model
cargo test -p taquilla-domain transition_table
cargo run -p taquilla-domain --example domain_demo
```

Experimentos:

1. Añade una variante `Capacity::Mixed { zones: Vec<Zone>, seats: Vec<Seat> }` y deja que el compilador te lleve a cada `match` que hay que completar.
2. Haz público el campo `status` de `Booking` y escribe en un test `booking.status = BookingStatus::Paid` sobre una reserva expirada. ¿Qué garantía has perdido?
3. Añade un estado `Refunded` al *typestate*, alcanzable solo desde `Paid`.

## Comprueba lo que sabes

```quiz
? ¿Por qué `Show` no puede derivar `Copy`?
- [ ] Porque tiene más de tres campos
- [x] Porque contiene `String`, que no es `Copy`
- [ ] Porque los structs públicos no pueden ser `Copy`
> `Copy` exige que todos los campos se puedan duplicar bit a bit. Un `String` es dueño de memoria del montón; duplicarlo así crearía dos dueños.

? Añades una variante nueva a un enum que se usa en diez `match` sin comodín `_`. ¿Qué ocurre?
- [ ] Compila; la variante nueva cae en el primer brazo
- [x] Los diez `match` dejan de compilar hasta que trates la variante
- [ ] Compila, pero hay un pánico en ejecución si llega la variante
> `match` es exhaustivo. Es la forma en que el compilador te guía al ampliar el dominio.

? ¿Qué devuelve `capacity.zone("vip")` si el aforo es `General`?
- [ ] `null`
- [x] `None`
- [ ] Un pánico
> El tipo de retorno es `Option<&Zone>`. La ausencia se representa con `None` y quien llama debe tratarla.

? ¿Cuál es la principal ventaja del *typestate* frente al enum de estados?
- [ ] Ocupa menos memoria en todos los casos
- [x] Una transición inválida es un error de compilación, no un `Result` en ejecución
- [ ] Permite guardar reservas en distintos estados en el mismo `Vec`
> Con *typestate* el método inválido no existe para ese tipo. A cambio, no puedes mezclar estados en una colección sin volver a un enum.

? En `match self { Capacity::General { capacity } => *capacity, ... }` con `self: &Capacity`, ¿qué tipo tiene `capacity`?
- [ ] `u32`, copiado del enum
- [x] `&u32`, una referencia al campo
- [ ] `Box<u32>`
> Al hacer `match` sobre una referencia, los patrones enlazan referencias a los campos (*binding modes*). Por eso hace falta `*capacity`.
```

## Autoevaluación

- [ ] Explico la diferencia entre `Option<T>` y `null` y no uso valores «mágicos» (cadenas vacías, `-1`).
- [ ] Sé qué hace `#[derive(...)]` y cuándo no se puede derivar un trait.
- [ ] Entiendo por qué `match self` sobre `&self` no mueve el valor.
- [ ] Puedo añadir una variante a un enum y dejar que el compilador me guíe.
- [ ] Sé usar `if let` y `let ... else` para casos con una sola variante de interés.
- [ ] Sé cuándo elegir enum de estados y cuándo *typestate*.

## Trampas habituales

- Usar un struct con un campo `tipo` y muchos `Option` en lugar de un enum con datos: permite estados imposibles.
- Derivar `Clone` en todo «por si acaso»: copias costosas escondidas.
- Escribir `_ =>` en cada `match`: pierdes la exhaustividad, que es justo la ventaja.
- Poner demasiada lógica en los enums: deja las reglas en los métodos de `Booking`.

## Para profundizar

- *The Rust Programming Language*, capítulos 5, 6 y 19 (patrones).
- *Effective Rust*, ítems 1 y 3.
- Rustlings: `structs`, `enums`, `options`.
- [The Typestate Pattern in Rust](https://cliffle.com/blog/rust-typestate/), de Cliff L. Biffle.

---

Anterior: [02 · Ownership y borrowing](02-ownership-borrowing.md) · [Índice](README.md) · Siguiente: [04 · Gestión de errores](04-errores.md)
