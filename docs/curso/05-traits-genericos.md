# 05 · Traits y genéricos

<!-- course: phase="A · Lenguaje" hours="8-10" summary="Traits, genéricos monomorfizados, dyn Trait, From y newtypes: dinero, identificadores, políticas de precio y repositorios." -->

**Rama:** `feature/m05-traits-generics` · **OpenSpec:** [`m05-traits-generics`](../../openspec/changes/archive/2026-12-10-m05-traits-generics/proposal.md) · **Plan original:** [módulo 05](../plan/05-traits-genericos.md)

## Qué vas a aprender

- Definir comportamiento con **traits** y métodos por defecto.
- Escribir código **genérico** y entender la *monomorfización*.
- Elegir entre despacho **estático** (genéricos, `impl Trait`) y **dinámico** (`dyn Trait`).
- El patrón **newtype** para que el compilador distinga identificadores y cantidades.
- Implementar traits estándar: `From`, `FromStr`, `Display`, `Add`, `Sum`.
- La **regla de coherencia** (*orphan rule*) y las macros declarativas `macro_rules!`.

## Puente desde Java

| Java | Rust |
|------|------|
| `interface` | `trait` |
| Métodos `default` | Implementaciones por defecto en el trait |
| `class X implements Y` | `impl Y for X`, también para tipos que no son tuyos (con la regla de coherencia) |
| Herencia de clases | No existe: composición y traits |
| Genéricos con borrado de tipos | Genéricos **monomorfizados**: una copia por tipo, sin coste en ejecución |
| Llamada virtual (siempre) | `dyn Trait` solo cuando lo pides; el resto es estático |
| Inyección con Spring | Pasar dependencias como genéricos o `Box<dyn Trait>` |
| Clase envoltorio para tipar | `struct Id(Uuid)` con coste cero |
| `BigDecimal` para dinero | Un entero de céntimos con su propio tipo |

## Las dos herramientas del capítulo

Un **trait** dice *qué sabe hacer* un tipo. Un **genérico** permite escribir código *una vez* para todos los tipos que sepan hacerlo. Juntos sustituyen a las interfaces, la herencia y los genéricos de Java, con una diferencia importante: tú eliges si la llamada se resuelve al compilar o en ejecución.

Cuatro piezas de sintaxis recorren todo el capítulo. Las tres primeras significan lo mismo y solo cambia dónde se escribe la condición:

| Sintaxis | Se lee | Java |
|----------|--------|------|
| `fn total<P: PricingPolicy>(policy: &P)` | «Para cualquier tipo `P` que implemente `PricingPolicy`» | `<P extends PricingPolicy> ... total(P policy)` |
| `fn total<P>(policy: &P) where P: PricingPolicy` | Lo mismo, con la condición al final; se usa cuando hay varias | — |
| `fn total(policy: &impl PricingPolicy)` | Lo mismo, abreviado, sin darle nombre al tipo | — |
| `fn total(policy: &dyn PricingPolicy)` | «Una referencia a *algo* que implementa `PricingPolicy`; cuál, se sabrá en ejecución» | `total(PricingPolicy policy)` |

`P: PricingPolicy` se llama **límite** (*trait bound*): restringe qué tipos valen para `P`. Se pueden sumar: `T: Display + Clone`.

También aparece `Box<T>`, que el capítulo 08 trata con calma. Es la forma de guardar un valor **en el montón**: en la pila queda solo un puntero. `Box<dyn PricingPolicy>` es un puntero a un valor de algún tipo que implementa el trait, lo más parecido en Rust a una variable Java de tipo interfaz.

Y un nombre que se repite: **coste cero**. Significa que una abstracción (un newtype, un genérico, un iterador) produce el mismo código máquina que escribirías a mano sin ella. No significa que el programa no cueste nada.

## Newtypes: identificadores que no se confunden

Hasta ahora `BookingId` envolvía un `u64`. En una plataforma de pagos, confundir un `SessionId` con un `BookingId`, o pasar argumentos en el orden equivocado, es un error carísimo. Los *newtypes* de [`ids.rs`](../../crates/domain/src/ids.rs) lo convierten en error de compilación:

```rust,compile_fail
struct SessionId(u128);
struct BookingId(u128);

fn charge(booking: BookingId, amount_cents: i64) { let _ = (booking.0, amount_cents); }

fn main() {
    let session = SessionId(7);
    charge(session, 4_500); // error[E0308]: mismatched types: expected `BookingId`, found `SessionId`
}
```

Cada identificador es un struct de una sola tupla con el `Uuid` **privado**. Se construye con [`from_uuid`](../../crates/domain/src/ids.rs#L26-L30 "pub const fn from_uuid") o con `From<Uuid>`, se imprime con `Display` y se lee de un texto con `FromStr`. El test [`newtypes_cost_nothing`](../../crates/domain/src/ids.rs#L84-L88 "fn newtypes_cost_nothing") comprueba que un `BookingId` ocupa exactamente lo mismo que un `Uuid`.

> [!IMPORTANT]
> **Abstracciones de coste cero.** En Java, `record BookingId(UUID value)` es un objeto más en el montón, con su cabecera y una indirección. En Rust, un newtype desaparece al compilar: tiene el tamaño y la representación del valor que envuelve, y los métodos se *inlinean*. Ganas seguridad de tipos sin pagar nada en ejecución.

### Una macro para no repetirse

Tres identificadores con las mismas cinco implementaciones serían ~120 líneas casi idénticas. La macro [`id_type!`](../../crates/domain/src/ids.rs#L13-L65 "macro_rules! id_type") las genera:

```rust
id_type!(
    /// Identifies a booking.
    BookingId
);
```

> [!IMPORTANT]
> **`macro_rules!` no existe en Java.** Es una macro *declarativa*: recibe fragmentos de sintaxis (`$name:ident`, atributos `$(#[$meta:meta])*`) y produce código que el compilador comprueba como si lo hubieras escrito a mano. No es sustitución de texto como en C: es higiénica y conoce la gramática de Rust. En Java recurrirías a Lombok o a un procesador de anotaciones.

## Dinero sin coma flotante

[`Money`](../../crates/domain/src/money.rs#L10-L24 "pub struct Money") guarda céntimos en un `i64` privado. Nunca `f64`: `0.1 + 0.2 != 0.3` en binario, y los errores de redondeo se acumulan.

```rust,run
fn main() {
    let a = 0.1_f64 + 0.2_f64;
    println!("0.1 + 0.2 = {a}  ¿igual a 0.3? {}", a == 0.3);
    let cents = 10_i64 + 20_i64;
    println!("10 + 20 céntimos = {cents}  ¿igual a 30? {}", cents == 30);
}
```

`Money` implementa traits estándar para comportarse como un número, pero solo con las operaciones que tienen sentido:

| Trait / método | Qué habilita |
|----------------|--------------|
| [`Add`](../../crates/domain/src/money.rs#L86-L97 "impl Add for Money") | `a + b`. Desbordar un `i64` de céntimos es un bug, así que hace `panic` en cualquier perfil en lugar de dar la vuelta en silencio |
| [`Sum`](../../crates/domain/src/money.rs#L99-L104 "impl Sum for Money") | `iter.sum::<Money>()` |
| [`Display`](../../crates/domain/src/money.rs#L106-L113 "impl fmt::Display for Money") | `format!("{m}")` → `45.05 EUR`, formateado con enteros |
| [`checked_mul`](../../crates/domain/src/money.rs#L42-L52 "pub fn checked_mul"), `checked_add` | Aritmética que devuelve `None` al desbordar, para datos no confiables |
| [`percent_bp`](../../crates/domain/src/money.rs#L63-L83 "pub fn percent_bp") | Porcentajes en **puntos básicos** (10 000 = 100 %), con un intermedio de 128 bits y redondeo explícito |

No hay `Mul<f64>` ni `Div`: si un tipo no debe dividirse, no se implementa, y la operación no compila. En Java no puedes sobrecargar operadores, así que acabas con `a.add(b)` y sin poder impedir `a.getValue() * 1.21`.

El total de una reserva usa ahora [`total`](../../crates/domain/src/booking.rs#L20-L43 "pub fn total") con `try_fold`, que se detiene en el primer `None`:

```rust
lines.iter().try_fold(Money::ZERO, |acc, line| {
    acc.checked_add(line.unit_price.checked_mul(line.quantity)?)
})
```

Fíjate en el `?` **dentro del cierre**: funciona con `Option` igual que con `Result`.

## Traits: una política de precio por tipo de espectáculo

[`PricingPolicy`](../../crates/domain/src/pricing.rs#L33-L43 "pub trait PricingPolicy") define qué es una política de precio:

```rust
pub trait PricingPolicy {
    fn unit_price(&self, request: &PriceRequest) -> Money;

    fn price_for(&self, request: &PriceRequest, quantity: u32) -> Option<Money> {
        self.unit_price(request).checked_mul(quantity)
    }
}
```

`price_for` es un **método por defecto**, como un `default` de una interfaz Java. Las tres implementaciones:

| Tipo | Política | Regla |
|------|----------|-------|
| Cine | [`FixedPrice`](../../crates/domain/src/pricing.rs#L45-L47 "pub struct FixedPrice") | Precio base |
| Concierto | [`DynamicPrice`](../../crates/domain/src/pricing.rs#L55-L60 "pub struct DynamicPrice") | Recargo lineal con la ocupación, hasta `max_surcharge_bp` |
| Deportivo | [`SeasonPassPrice`](../../crates/domain/src/pricing.rs#L73-L80 "pub struct SeasonPassPrice") | Descuento si se compran `min_sessions` sesiones o más |

`FixedPrice` es un struct **sin campos**: ocupa 0 bytes. [`PriceRequest`](../../crates/domain/src/pricing.rs#L22-L31 "pub struct PriceRequest") agrupa lo que cualquier política necesita (precio base, ocupación y número de sesiones), en lugar de la firma de dos parámetros del plan original, que no permitía el descuento por abono.

## Estático o dinámico

El mismo trait se puede usar de dos maneras. Las dos están en [`pricing.rs`](../../crates/domain/src/pricing.rs#L1-L11 "//! Pricing policies"):

**Despacho estático** con un genérico, [`total`](../../crates/domain/src/pricing.rs#L93-L101 "pub fn total<P"):

```rust
pub fn total<P: PricingPolicy + ?Sized>(policy: &P, request: &PriceRequest, quantity: u32) -> Option<Money>
```

El compilador genera **una copia de la función por cada tipo** con el que se llama (*monomorfización*). Las llamadas son directas y el optimizador puede *inlinear* `unit_price`. Es lo contrario del borrado de tipos de Java, donde `List<String>` y `List<Integer>` son la misma clase en ejecución.

**Despacho dinámico** con un *trait object*, [`Policies`](../../crates/domain/src/pricing.rs#L103-L107 "pub type Policies"):

```rust
pub type Policies = HashMap<ShowKind, Box<dyn PricingPolicy + Send + Sync>>;
```

`Box<dyn PricingPolicy>` es un puntero «gordo»: dirección del valor más dirección de su *vtable*. Permite guardar políticas de tipos distintos en el mismo mapa y elegir en ejecución según el tipo de espectáculo. [`calculate_total`](../../crates/domain/src/pricing.rs#L130-L149 "pub fn calculate_total") lo hace y detecta tres errores: tipo sin política, cantidad inválida y desbordamiento (las variantes nuevas [`NoPricingPolicy`](../../crates/domain/src/error.rs#L55-L57 "NoPricingPolicy(ShowKind)") y [`AmountOverflow`](../../crates/domain/src/error.rs#L59-L61 "AmountOverflow,") de `BookingError`).

```compare
--- java
// Siempre despacho virtual; el JIT puede desvirtualizar si tiene suerte
Map<ShowKind, PricingPolicy> policies = Map.of(
    CINEMA, new FixedPrice(),
    CONCERT, new DynamicPrice(5_000));
Money price = policies.get(kind).unitPrice(request);
--- rust
// Tú eliges: genérico (estático) o dyn (dinámico)
let static_total = total(&DynamicPrice { max_surcharge_bp: 5_000 }, &req, 2);

let policies: Policies = default_policies();
let dynamic_total = total(&**policies.get(&kind).unwrap(), &req, 2);
```

Qué hace el compilador en cada caso:

```mermaid
flowchart TB
    subgraph estatico ["Despacho estático: total&lt;P&gt;(policy: &P)"]
        direction LR
        src["Una función genérica<br/>en el código fuente"] -->|"monomorfización"| c1["total para FixedPrice"]
        src --> c2["total para DynamicPrice"]
        src --> c3["total para SeasonPassPrice"]
    end
    subgraph dinamico ["Despacho dinámico: Box&lt;dyn PricingPolicy&gt;"]
        direction LR
        ptr["Puntero gordo<br/>dato + vtable"] --> data["El valor:<br/>DynamicPrice { ... }"]
        ptr --> vtable["vtable de DynamicPrice:<br/>dirección de unit_price,<br/>de price_for..."]
    end
```

| | Estático (genérico, `impl Trait`) | Dinámico (`dyn Trait`) |
|-|-----------------------------------|------------------------|
| Cuándo se elige la implementación | Al compilar | En ejecución, consultando la *vtable* |
| Coste por llamada | Ninguno; se puede insertar en línea | Una indirección; no se inserta en línea |
| Tamaño del binario | Una copia por tipo usado | Una sola copia |
| Tipos distintos en una misma colección | No: un `Vec<P>` es de un único `P` | Sí: `Vec<Box<dyn Trait>>` |
| Lo más parecido en Java | No existe (Java borra los tipos) | Cualquier llamada a través de una interfaz |

Detalles que conviene entender:

- **`?Sized`**: por defecto, un parámetro genérico debe tener tamaño conocido en compilación. `dyn PricingPolicy` no lo tiene (cada implementación mide distinto). `?Sized` relaja esa restricción, de modo que la misma función `total` acepta tanto `&DynamicPrice` como `&dyn PricingPolicy`. El test [`generic_and_dyn_give_the_same_result`](../../crates/domain/src/pricing.rs#L197-L202 "fn generic_and_dyn_give_the_same_result") lo demuestra.
- **`&**policy`**: `policies.get` devuelve `&Box<dyn ...>`. El primer `*` quita la referencia, el segundo entra en la caja, y `&` vuelve a prestar: `&dyn PricingPolicy`.
- **`+ Send + Sync`**: los *trait objects* no heredan automáticamente estas garantías de hilos. Hacen falta para compartir las políticas entre tareas en los servicios (capítulos 09 y 10).

> [!TIP]
> ¿Cuándo usar cada uno? **Genérico por defecto**: más rápido y el compilador sabe más. **`dyn Trait`** cuando necesitas una colección heterogénea, elegir la implementación en ejecución o reducir el tamaño del binario (una copia en lugar de muchas). Usar `dyn` «porque así se hacen las interfaces en Java» es la trampa habitual.

## Repositorios como trait

[`ShowRepository`](../../crates/domain/src/repository.rs#L12-L19 "pub trait ShowRepository") abstrae el almacenamiento. Hoy lo implementa [`InMemoryShowRepository`](../../crates/domain/src/repository.rs#L21-L25 "pub struct InMemoryShowRepository") con un `HashMap`; en el capítulo 11 llegará Postgres.

- [`insert`](../../crates/domain/src/repository.rs#L42-L51 "fn insert @2") usa la **API `entry`**: busca la clave una sola vez y decide si insertar. En Java harías `containsKey` + `put` (dos búsquedas) o `putIfAbsent`.
- [`find`](../../crates/domain/src/repository.rs#L53-L55 "fn find @2") devuelve `Option<&Show>`: un préstamo del repositorio, sin copiar el espectáculo.
- [`publish`](../../crates/domain/src/repository.rs#L86-L103 "pub fn publish") es genérica en `R: ShowRepository` y valida título y ciudad antes de insertar.

## La regla de coherencia

Puedes implementar **tu** trait para un tipo ajeno (`impl PricingPolicy for String`) o un trait ajeno para **tu** tipo (`impl Display for Money`). Lo que no puedes es implementar un trait ajeno para un tipo ajeno:

```rust,compile_fail
use std::fmt;

// Ni `Display` ni `Vec<u8>` son de este crate.
impl fmt::Display for Vec<u8> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "bytes") }
}
// error[E0117]: only traits defined in the current crate can be implemented for types defined outside of the crate
fn main() {}
```

La regla (*orphan rule*) garantiza que nunca haya dos implementaciones del mismo trait para el mismo tipo en crates distintos. La salida habitual es... un newtype: `struct Bytes(Vec<u8>)` sí es tuyo.

## Tests de propiedades

Además de los tests de tabla (como [`dynamic_price_table`](../../crates/domain/src/pricing.rs#L168-L179 "fn dynamic_price_table")), los [tests de propiedades](../../crates/domain/src/pricing.rs#L235-L250 "proptest! {") con `proptest` generan cientos de entradas aleatorias y comprueban invariantes:

- El precio dinámico nunca baja del precio base ni supera base más el recargo máximo.
- Más ocupación nunca abarata una entrada (monotonía).

Si `proptest` encuentra un contraejemplo, lo **reduce** al caso más pequeño que falla y lo guarda para repetirlo. Es parecido a jqwik en Java.

## Pruébalo tú

```bash
git switch feature/m05-traits-generics
cargo test -p taquilla-domain pricing
cargo test -p taquilla-domain ids
cargo doc -p taquilla-domain --open   # mira cómo documenta rustdoc lo que genera id_type!
```

Experimentos:

1. Implementa una política `EarlyBirdPrice` (descuento si faltan más de 30 días) y regístrala para conciertos en `default_policies`.
2. Quita `+ Send + Sync` del alias `Policies`. Todavía compila; anota la pregunta y vuelve a ella en el capítulo 09.
3. Intenta `Money::from_cents(100) * 2` y lee el error: ¿qué trait falta? ¿Debería existir?

## Comprueba lo que sabes

```quiz
? ¿Qué es la monomorfización?
- [ ] Borrar los tipos genéricos en tiempo de compilación, como Java
- [x] Generar una copia especializada de la función genérica para cada tipo concreto con que se usa
- [ ] Convertir un genérico en un `dyn Trait`
> Cada instancia es código especializado y optimizable. El coste es binario más grande y compilación más lenta.

? ¿Por qué `Policies` usa `Box<dyn PricingPolicy + Send + Sync>` y no un genérico?
- [ ] Porque los genéricos no se pueden guardar en un `HashMap`
- [x] Porque el mapa contiene políticas de tipos distintos y se elige una en ejecución
- [ ] Porque `dyn` siempre es más rápido
> Un `HashMap<K, P>` genérico solo admitiría un tipo `P`. Para mezclar `FixedPrice` y `DynamicPrice` hace falta borrar el tipo con un *trait object*.

? ¿Qué permite `?Sized` en `fn total<P: PricingPolicy + ?Sized>(policy: &P, ...)`?
- [x] Que `P` sea un tipo sin tamaño conocido, como `dyn PricingPolicy`
- [ ] Que `P` sea opcional
- [ ] Que `policy` pueda ser `null`
> Los parámetros genéricos son `Sized` por defecto. Detrás de una referencia, un tipo sin tamaño es válido.

? ¿Cuál de estas implementaciones viola la regla de coherencia en el crate `taquilla-domain`?
- [ ] `impl fmt::Display for Money`
- [ ] `impl PricingPolicy for String`
- [x] `impl fmt::Display for Vec<String>`
> Trait ajeno (`Display`) para tipo ajeno (`Vec`). Al menos uno de los dos debe ser del crate.

? ¿Cuánto ocupa en memoria un `BookingId` que envuelve un `Uuid`?
- [ ] 16 bytes más la cabecera del objeto
- [x] Exactamente 16 bytes, lo mismo que el `Uuid`
- [ ] 24 bytes por el puntero
> Un newtype no añade nada: mismo tamaño y misma representación.
```

## Autoevaluación

- [ ] Explico la diferencia entre `impl Trait` en argumento, en retorno y `dyn Trait`.
- [ ] Sé por qué hace falta `Box<dyn Trait + Send + Sync>` para compartir entre tareas.
- [ ] Sé qué es la regla de coherencia y cómo esquivarla con un newtype.
- [ ] Uso `From`/`TryFrom`/`FromStr` en vez de funciones sueltas de conversión.
- [ ] Ninguna cantidad de dinero es un `f32` o `f64`.

## Trampas habituales

- Usar `dyn Trait` por reflejo («como una interfaz de Java»): el genérico suele ser más rápido y más simple.
- Exigir `Clone` o `Copy` en genéricos sin necesitarlo.
- Un trait con demasiados métodos: divídelo (segregación de interfaces).
- Coma flotante para dinero.

## Para profundizar

- *The Rust Programming Language*, capítulos 10 (genéricos y traits) y 18 (*trait objects*).
- *Effective Rust*, ítems 2, 5, 6, 10 y 12.
- *The Little Book of Rust Macros*, para `macro_rules!`.
- Rustlings: `generics`, `traits`, `conversions`, `macros`.

---

Anterior: [04 · Gestión de errores](04-errores.md) · [Índice](README.md) · Siguiente: [06 · Colecciones, iteradores y serde](06-colecciones-serde.md)
