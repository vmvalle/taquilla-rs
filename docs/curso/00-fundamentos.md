# 00 · Fundamentos del lenguaje

<!-- course: phase="A · Lenguaje" hours="4-6" summary="Variables, tipos, funciones, control de flujo, texto, structs, enums y traits: la sintaxis de Rust antes de entrar en Taquilla." -->

**Rama:** `feature/m00-basics` · **OpenSpec:** [`m00-basics`](../../openspec/changes/archive/2026-12-10-m00-basics/proposal.md) · **Código:** [`crates/basics`](../../crates/basics)

Este capítulo es la base para leer el código de Taquilla sin tropezar con la sintaxis. Lo recorre todo con ejemplos pequeños de una taquilla de barrio (un recinto, unas butacas, unos precios), escritos en el crate [`taquilla-basics`](../../crates/basics/src/lib.rs#L1-L14 "//! Rust fundamentals"). Ese crate no lo usa ningún servicio: el modelo de verdad empieza en el capítulo 03. Si antes quieres ver qué vas a construir, la página de [arquitectura](arquitectura.md) muestra los seis servicios y cómo se comunican.

> [!NOTE]
> Este fichero también es documentación del crate `taquilla-basics` (módulo `chapter`). `cargo test` compila **cada bloque de Rust de esta página**: los marcados con ▶ deben ejecutarse sin fallar y los que no compilan a propósito deben fallar con el código de error que indican.

## Qué vas a aprender

- Cómo se declaran variables y por qué son inmutables por defecto; qué son el *shadowing*, `const` y `static`.
- Los tipos básicos: enteros con y sin signo, desbordamiento, coma flotante, `bool`, `char`, tuplas y arrays, y cómo se convierte de uno a otro.
- Funciones, y por qué en Rust casi todo es una **expresión**.
- Control de flujo: `if` como expresión, `loop`, `while`, `for`, rangos y `match`.
- Texto: la diferencia entre `String` y `&str`, y por qué `len()` cuenta bytes.
- Cómo se programa sin clases: `struct` + `impl`, métodos, constructores, `derive` y `Display`.
- Enums con datos, `Option` en lugar de `null`, `Result` en lugar de excepciones y traits en lugar de interfaces.

## Puente desde Java

| Java | Rust | Dónde se ve |
|------|------|-------------|
| `var x = 1;` / `final int x = 1;` | `let mut x = 1;` / `let x = 1;` | [Variables](#variables) |
| `int`, `long`, `byte`, `double` | `i32`, `i64`, `u8` (sin signo), `f64` | [Tipos escalares](#tipos-escalares) |
| Promoción automática `int` → `long` | Conversión explícita: `i64::from(x)` | [Conversiones](#conversiones-entre-numeros) |
| `String` | `String` (propio) y `&str` (prestado) | [Texto](#texto-string-y-str) |
| `cond ? a : b` | `if cond { a } else { b }` | [Funciones](#funciones-y-expresiones) |
| `switch` | `match` exhaustivo | [match](#match) |
| `for (var s : seats)` | `for s in seats` | [Bucles](#bucles) |
| `class` | `struct` (datos) + `impl` (comportamiento) | [Sin clases](#rust-no-tiene-clases) |
| Constructor | Función asociada, por convención `new` | [Sin clases](#rust-no-tiene-clases) |
| `toString()` / `equals()` | `impl Display` / `#[derive(PartialEq)]` | [Sin clases](#rust-no-tiene-clases) |
| `enum` | `enum` cuyas variantes llevan datos | [Enums](#enums-con-datos) |
| `null` | `Option<T>` | [Sin null](#sin-null-option) |
| Excepciones | `Result<T, E>` | [Sin excepciones](#sin-excepciones-result) |
| `interface` | `trait` | [Traits](#traits-las-interfaces-de-rust) |
| Herencia | Composición y traits | [Sin clases](#rust-no-tiene-clases) |
| `ArrayList<T>` | `Vec<T>` | [Tuplas, arrays y Vec](#tuplas-arrays-y-vec) |
| Recolector de basura | *Ownership*, comprobado al compilar | Capítulo 02 |

## De Java a Rust: qué cambia de verdad

Antes de la sintaxis conviene tener el mapa. Un programa Java se compila a *bytecode* y lo ejecuta la JVM, que interpreta, optimiza sobre la marcha (JIT) y recoge la memoria (GC). Un programa Rust se compila directamente a un **binario nativo**: no hay máquina virtual, ni JIT, ni recolector de basura acompañando al programa.

```mermaid
flowchart LR
    subgraph Java
        j1[".java"] -->|javac| j2[".class<br/>bytecode"]
        j2 -->|"JVM: intérprete, JIT y GC"| j3([ejecución])
    end
    subgraph Rust
        r1[".rs"] -->|"rustc, lanzado por cargo"| r2["binario nativo"]
        r2 -->|"sistema operativo"| r3([ejecución])
    end
```

Como nadie vigila el programa mientras corre, casi todas las comprobaciones se hacen **al compilar**. Esa es la idea que explica el resto del lenguaje: el compilador de Rust es más exigente que `javac` porque hace el trabajo que en Java hacen la JVM y los tests.

| Tema | En Java | En Rust | Capítulo |
|------|---------|---------|----------|
| Memoria | El GC libera cuando puede | Cada valor tiene un dueño y se libera al salir de su ámbito | 02 |
| Valores que pueden faltar | `null` y `NullPointerException` | `Option<T>`; no existe `null` | 00, 03 |
| Errores | Excepciones | `Result<T, E>`, un valor que se devuelve | 00, 04 |
| Modelo de tipos | Clases con herencia | `struct` y `enum` con datos, más `trait` | 00, 03, 05 |
| Mutabilidad | Mutable salvo `final` | Inmutable salvo `mut` | 00 |
| Hilos | Los errores de sincronización aparecen en ejecución | Compartir sin sincronizar no compila | 08, 12 |
| Genéricos | Borrado de tipos | Una copia del código por tipo, sin coste en ejecución | 05 |

### Vocabulario mínimo

Estas palabras aparecen desde la primera página. No hace falta memorizarlas: vuelve a esta tabla cuando alguna te frene.

| Término | Qué es | Parecido en Java |
|---------|--------|------------------|
| *crate* | La unidad que se compila: una biblioteca o un programa | Un módulo de Maven, un `.jar` |
| Cargo | La herramienta que compila, prueba y gestiona dependencias | Maven o Gradle |
| *trait* | Un contrato de métodos que un tipo implementa | `interface` |
| Macro (`println!`) | Código que genera código al compilar; se reconoce por el `!` | No hay; lo más cercano son los procesadores de anotaciones |
| Atributo (`#[derive(Debug)]`) | Una instrucción para el compilador sobre lo que viene debajo | Una anotación |
| Préstamo (`&x`) | Usar un valor sin quedárselo | Pasar una referencia, pero con reglas |
| Pánico (*panic*) | Fallo irrecuperable que detiene el hilo; indica un error de programación | Una `RuntimeException` que nadie captura |
| Genérico (`Vec<T>`) | Un tipo o función con un hueco para otro tipo | `List<T>` |
| *Closure* (`\|x\| x + 1`) | Una función anónima que puede usar variables de su entorno | Una lambda |
| Expresión | Código que produce un valor; en Rust lo son `if`, `match` y los bloques | `cond ? a : b` |

## Antes de empezar: instalar y ejecutar

Instala el toolchain con [rustup](https://rustup.rs) y crea un proyecto de prueba:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cargo new hola && cd hola
cargo run            # compila y ejecuta src/main.rs
```

Todo programa empieza en `main`:

```rust,run
fn main() {
    println!("Hola, Taquilla");
}
```

En la web del curso, el botón ▶ de un ejemplo lo abre en el [Rust Playground](https://play.rust-lang.org), donde puedes cambiarlo y ejecutarlo sin instalar nada. En el capítulo 01 verás Cargo y el workspace con calma.

## Comentarios y nombres

```rust
// Comentario de línea. /* Comentario de bloque */ también existe, pero casi no se usa.

/// Comentario de documentación del elemento que sigue (como `/** */` en Java).
/// Admite Markdown, y sus bloques de código se ejecutan como tests (doctests).
fn total_seats() -> u32 {
    300
}
# fn main() {}
```

`//!` es la variante que se escribe al principio de un fichero y documenta el módulo entero, como hace [`lib.rs`](../../crates/basics/src/lib.rs#L1-L14 "//! Rust fundamentals").

Las convenciones de nombres no son una guía de estilo opcional: el compilador avisa si no las sigues.

| Elemento | Convención | Ejemplo |
|----------|------------|---------|
| Variables, funciones, módulos | `snake_case` | `total_seats`, `parse_quantity` |
| Tipos, traits, variantes de enum | `UpperCamelCase` | `Venue`, `TicketKind::Vip` |
| Constantes y `static` | `SCREAMING_SNAKE_CASE` | `MAX_TICKETS_PER_ORDER` |

## Variables

`let` declara una variable. Es **inmutable** salvo que añadas `mut`. El tipo casi nunca se escribe: el compilador lo deduce, igual que con `var` en Java, pero también a partir del uso posterior.

```rust,run
fn main() {
    let venue = "Sala Galileo";   // &str, deducido
    let capacity: u32 = 300;      // tipo explícito
    let mut sold = 0;             // mutable; su tipo se deduce de cómo se usa: u32
    sold += 120;
    println!("{venue}: {sold} de {capacity} vendidas");
}
```

Si olvidas `mut`, el compilador no te deja reasignar:

```rust,compile_fail,E0384
fn main() {
    let sold = 0;
    sold += 2;
}
```

```text
error[E0384]: cannot assign twice to immutable variable `sold`
 --> src/main.rs:3:5
  |
2 |     let sold = 0;
  |         ---- first assignment to `sold`
3 |     sold += 2;
  |     ^^^^^^^^^ cannot assign twice to immutable variable
  |
help: consider making this binding mutable
  |
2 |     let mut sold = 0;
  |         +++
```

Lee los errores enteros: el compilador de Rust suele decir qué falla, dónde y cómo arreglarlo.

[`total_seats`](../../crates/basics/src/variables.rs#L17-L33 "pub fn total_seats") suma las butacas de cada fila. El acumulador cambia en el bucle, así que es `let mut total`.

> [!IMPORTANT]
> **Shadowing: redeclarar un nombre.** Un segundo `let` con el mismo nombre crea una variable *nueva*, que puede ser de otro tipo, y oculta la anterior. [`parse_quantity`](../../crates/basics/src/variables.rs#L35-L59 "pub fn parse_quantity") lo usa para que `quantity` pase del texto tecleado al texto sin espacios y luego a número, sin inventar `quantityStr` y `quantityInt`. En Java redeclarar una variable en el mismo ámbito es un error.

```rust,run
fn main() {
    let quantity = " 3 ";              // &str
    let quantity = quantity.trim();    // &str sin espacios
    let quantity: u32 = quantity.parse().unwrap(); // u32
    assert_eq!(quantity + 1, 4);
}
```

### `const` y `static`

- [`const MAX_TICKETS_PER_ORDER`](../../crates/basics/src/variables.rs#L4-L9 "pub const MAX_TICKETS_PER_ORDER") es un valor que el compilador copia allí donde se usa, como un `static final int` de Java. El tipo es obligatorio.
- [`static BOX_OFFICE_NAME`](../../crates/basics/src/variables.rs#L11-L15 "pub static BOX_OFFICE_NAME") es un único valor con una dirección fija durante todo el programa. Se usa poco: elige `const` salvo que necesites esa dirección.

Una variable que empieza por `_` no genera el aviso de «variable sin usar», y `_` a secas descarta un valor.

## Tipos escalares

### Enteros

| Tamaño | Con signo | Sin signo | Java |
|--------|-----------|-----------|------|
| 8 bits | `i8` | `u8` | `byte` (con signo) |
| 16 bits | `i16` | `u16` | `short`, `char` (sin signo) |
| 32 bits | `i32` | `u32` | `int` |
| 64 bits | `i64` | `u64` | `long` |
| 128 bits | `i128` | `u128` | — |
| Tamaño de puntero | `isize` | `usize` | — |

- Si no hay otra pista, un entero es `i32`.
- `usize` es el tipo de los índices y longitudes: `vec.len()` devuelve `usize`, y para indexar hace falta un `usize`.
- Los tipos sin signo no existen en Java. Úsalos para lo que nunca es negativo: aforos, cantidades, índices. El compilador rechaza `let seats: u32 = -1;`.
- Los literales admiten separadores y sufijos: `1_000_000`, `0xff`, `0b1010`, `2_000u32`.

> [!IMPORTANT]
> **El desbordamiento no pasa en silencio.** En Java, `Integer.MAX_VALUE + 1` da un número negativo sin avisar. En Rust, en modo *debug* (tests incluidos) el desbordamiento es un **pánico**, un fallo que detiene el hilo con un mensaje; en *release* da la vuelta como en Java. Cuando el límite importa, se dice explícitamente qué hacer: `checked_add` devuelve `None` si no cabe ([`add_sold`](../../crates/basics/src/types.rs#L71-L84 "pub const fn add_sold")), `saturating_sub` se queda en el límite ([`seats_left`](../../crates/basics/src/types.rs#L86-L98 "pub const fn seats_left")) y `wrapping_add` da la vuelta a propósito.

```rust,run
fn main() {
    let sold: u8 = 250;
    assert_eq!(sold.checked_add(10), None);  // no cabe en un u8
    assert_eq!(sold.saturating_add(10), 255);
    assert_eq!(sold.wrapping_add(10), 4);    // 260 - 256
}
```

### Coma flotante, `bool` y `char`

- `f64` (el habitual) y `f32`. Sirven para estadísticas, como la nota media de [`average_rating`](../../crates/basics/src/types.rs#L100-L119 "pub fn average_rating"), **nunca para dinero**: `0.1 + 0.2` no es `0.3`. Taquilla guarda importes como céntimos en un entero dentro del tipo [`Money`](../../crates/domain/src/money.rs#L10-L24 "pub struct Money") del capítulo 03.
- `bool` vale `true` o `false`. Una condición tiene que ser un `bool`: no hay «valores verdaderos» como `0` o una cadena vacía.
- `char` es un carácter Unicode completo de 4 bytes, no una unidad UTF-16 de 2 bytes como en Java. `'ñ'` y `'🎫'` son un único `char`. [`row_index`](../../crates/basics/src/types.rs#L28-L46 "pub fn row_index") convierte la letra de una fila en su posición.

## Conversiones entre números

Rust **nunca** convierte un número a otro tipo de forma implícita, ni siquiera para ampliarlo:

```rust,compile_fail,E0308
fn main() {
    let price: u32 = 4_500;
    let total: u64 = price * 2;
}
```

Hay tres herramientas, de más segura a menos:

| Forma | Cuándo | Ejemplo |
|-------|--------|---------|
| `From` / `into()` | La conversión no puede perder información | `u64::from(price)` |
| `TryFrom` / `try_into()` | Puede no caber: devuelve un `Result` | `u8::try_from(300)` es un error |
| `as` | Conversión cruda: trunca o redondea sin avisar | `300_u32 as u8` vale `44` |

[`weekly_summary`](../../crates/basics/src/types.rs#L48-L69 "pub fn weekly_summary") suma ventas `u32` en un total `u64` con `u64::from`, y [`average_rating`](../../crates/basics/src/types.rs#L100-L119 "pub fn average_rating") usa `u32::try_from` para la longitud de la lista. Clippy, en el modo estricto que usa este repositorio, avisa de cada `as` que puede perder información.

Para convertir texto en número se usa `parse`, que también devuelve un `Result`: `"42".parse::<u32>()`.

## Tuplas, arrays y Vec

```rust,run
fn main() {
    // Tupla: valores de tipos distintos, de tamaño fijo.
    let seat: (char, u16) = ('F', 12);
    let (row, number) = seat;           // desestructurar
    assert_eq!(seat.0, row);            // o acceder por posición
    println!("Butaca {row}-{number}");

    // Array: tamaño fijo, que forma parte del tipo, y vive en la pila.
    let week: [u32; 7] = [120, 80, 95, 110, 300, 450, 200];
    let empty_row = [false; 20];        // 20 veces `false`
    println!("Viernes: {}, butacas: {}", week[4], empty_row.len());

    // Vec: lista que crece, en el montón. El capítulo 06 la ve a fondo.
    let mut queue = vec![2, 4];
    queue.push(1);
    assert_eq!(queue.len(), 3);
}
```

- [`Seat`](../../crates/basics/src/types.rs#L4-L8 "pub type Seat") es un alias de la tupla `(char, u16)`, y [`seat_label`](../../crates/basics/src/types.rs#L16-L26 "pub fn seat_label") la desestructura.
- La tupla vacía `()` se llama *unit*: es lo que devuelve una función que no devuelve nada, el `void` de Rust.
- Acceder a un índice fuera de rango no lanza una excepción: provoca un **pánico**, que detiene el hilo. Si el índice puede no existir, `week.get(9)` devuelve un `Option`.
- `&[u32]` es un *slice*: una vista prestada de una secuencia (de un array, de un `Vec`...). Muchas funciones de este capítulo reciben `&[T]` para aceptar cualquiera de ellas. El `&` significa «prestado» y es el tema del capítulo 02.

## Funciones y expresiones

```rust,ignore
fn order_total(price_cents: u32, quantity: u32) -> (u64, u64, u64) {
//  nombre     parámetros con tipo obligatorio      tipo devuelto
    ...
}
```

Los tipos de los parámetros y del resultado son obligatorios: el compilador deduce tipos dentro de una función, nunca en su firma. Sin `->`, la función devuelve `()`.

> [!IMPORTANT]
> **Casi todo es una expresión.** Un bloque `{ ... }` produce el valor de su última expresión escrita **sin `;`**. Por eso el cuerpo de una función no necesita `return`, y `if` sustituye al operador ternario de Java. En [`booking_fee`](../../crates/basics/src/functions.rs#L6-L20 "pub const fn booking_fee") el `if` es la última expresión: `if fee < 50 { 50 } else { fee }`.

[`order_total`](../../crates/basics/src/functions.rs#L22-L39 "pub fn order_total") devuelve tres valores en una tupla (en Java harías un `record`) y calcula las comisiones dentro de un bloque que también es una expresión:

```rust,run
fn main() {
    let price = 4_500_u64;
    let fees = {
        let per_ticket = price / 10;
        per_ticket * 2        // sin `;`: es el valor del bloque
    };
    assert_eq!(fees, 900);
}
```

`return` existe para salir antes de tiempo, como hace [`discount_percent`](../../crates/basics/src/functions.rs#L41-L59 "pub const fn discount_percent") con los menores de tres años.

Un `;` de más convierte la última expresión en sentencia, y la función pasa a devolver `()`:

```rust,compile_fail,E0308
fn booking_fee(price_cents: u32) -> u32 {
    price_cents / 10;
}
# fn main() {}
```

Dos ausencias que notarás viniendo de Java: **no hay sobrecarga** (dos funciones no pueden llamarse igual en el mismo ámbito) ni **parámetros con valor por defecto**. Se usan nombres distintos (`new`, `with_capacity`) o un `struct` de opciones.

## Control de flujo

### `if`

```rust,run
fn main() {
    let available = 3;
    let message = if available == 0 {
        "agotado"
    } else if available < 10 {
        "últimas entradas"
    } else {
        "a la venta"
    };
    println!("{message}");
}
```

Sin paréntesis en la condición, llaves siempre obligatorias, y la condición tiene que ser un `bool`:

```rust,compile_fail,E0308
fn main() {
    let available = 3;
    if available {
        println!("quedan entradas");
    }
}
```

### Bucles

| Bucle | Para qué | En `taquilla-basics` |
|-------|----------|----------------------|
| `loop { }` | Repetir hasta un `break`, que puede devolver un valor | [`first_free_seat`](../../crates/basics/src/control_flow.rs#L26-L48 "pub fn first_free_seat") |
| `while cond { }` | Repetir mientras se cumpla una condición | [`customers_served`](../../crates/basics/src/control_flow.rs#L50-L69 "pub fn customers_served") |
| `for x in ... { }` | Recorrer un rango o una colección | [`row_labels`](../../crates/basics/src/control_flow.rs#L71-L86 "pub fn row_labels") |
| `'label: for` | Salir de varios bucles a la vez con `break 'label` | [`first_free_pair`](../../crates/basics/src/control_flow.rs#L88-L111 "pub fn first_free_pair") |

```rust,run
fn main() {
    for seat in 1..=3 {          // 1, 2, 3 (rango inclusivo)
        print!("{seat} ");
    }
    for seat in (1..4).rev() {   // 3, 2, 1 (1..4 excluye el 4)
        print!("{seat} ");
    }
    let prices = [2_000, 3_500];
    for price in prices {
        print!("{price} ");
    }
    for (position, price) in prices.iter().enumerate() {
        print!("#{position}={price} ");
    }
    println!();

    let mut attempts = 0;
    let seat = loop {
        attempts += 1;
        if attempts == 3 {
            break attempts * 10;  // el valor de todo el `loop`
        }
    };
    assert_eq!(seat, 30);
}
```

No existe el `for (int i = 0; i < n; i++)` de C y Java: se escribe `for i in 0..n`. Y casi siempre se recorre la colección directamente en lugar de sus índices; los iteradores del capítulo 06 hacen el resto.

### `match`

`match` es un `switch` con superpoderes: compara contra valores, rangos (`3..=17`), alternativas (`1 | 2`) y patrones con condiciones (`x if x > 10`). Es una expresión y es **exhaustivo**: si un valor posible no tiene rama, no compila. [`age_band`](../../crates/basics/src/control_flow.rs#L4-L24 "pub const fn age_band") clasifica edades:

```rust,ignore
match age {
    0..=2 => "baby",
    3..=17 => "child",
    65.. => "senior",
    _ => "adult",   // `_` cubre el resto: sin esta rama, faltarían 18..=64
}
```

```rust,compile_fail,E0004
fn age_band(age: u8) -> &'static str {
    match age {
        0..=17 => "child",
        65.. => "senior",
    }
}
# fn main() {}
```

## Texto: `String` y `&str`

Rust tiene dos tipos de texto principales y los dos son siempre UTF-8 válido:

| | `String` | `&str` |
|-|----------|--------|
| Qué es | Texto **propio**, en el montón, que puede crecer | Una **vista prestada** de texto que vive en otro sitio |
| Parecido en Java | `StringBuilder` | Un `String` que no puedes modificar ni guardar sin copiar |
| Cómo se crea | `String::from("x")`, `"x".to_owned()`, `format!(...)` | Un literal `"x"`, o `&s` a partir de un `String` |
| Cuándo usarlo | Para devolver o guardar texto | Para recibir texto como parámetro |

Por eso [`ticket_line`](../../crates/basics/src/text.rs#L4-L22 "pub fn ticket_line") recibe dos `&str` y devuelve un `String` nuevo. Un literal como `"Hamlet"` es un `&'static str`: texto grabado en el binario que vive todo el programa (el `'static` se explica en el capítulo 08).

```rust,run
fn main() {
    let show = String::from("Hamlet");
    let mut line = show.clone();       // copia explícita: los String no se copian solos
    line.push_str(" · F-12");
    let label = format!("{line} · {} €", 45);
    println!("{label}");

    let title: &str = &show;           // prestar un String como &str
    assert_eq!(title.to_uppercase(), "HAMLET");
}
```

> [!WARNING]
> **`len()` cuenta bytes, no caracteres.** `"Señ".len()` es 4 porque `ñ` ocupa dos bytes en UTF-8. Cortar con `&s[0..2]` en mitad de un carácter provoca un pánico, y `s[0]` ni siquiera compila. Para recorrer caracteres se usa `chars()`, como en [`initials`](../../crates/basics/src/text.rs#L24-L44 "pub fn initials"), y para cortar sin romper nada, `char_indices()`, como en [`shorten`](../../crates/basics/src/text.rs#L46-L64 "pub fn shorten").

`println!` y `format!` usan `{}` para mostrar un valor a una persona (el trait `Display`) y `{:?}` para depurarlo (`Debug`). Algunos formatos útiles: `{:>6}` alinea a la derecha, `{:.2}` deja dos decimales, `{:02}` rellena con ceros y `{name}` captura una variable por su nombre.

## Rust no tiene clases

Un tipo de Rust separa **datos** y **comportamiento**:

- `struct` declara los campos.
- Uno o varios bloques `impl` añaden funciones y métodos.
- Los traits (más abajo) declaran contratos que varios tipos cumplen.

```compare
--- java
public class Venue {
    private final String name;
    private final int capacity;
    private int sold;

    public Venue(String name, int capacity) {
        this.name = name;
        this.capacity = capacity;
    }

    public int available() { return capacity - sold; }

    public void sell(int quantity) {
        if (quantity > available()) throw new IllegalStateException();
        sold += quantity;
    }

    @Override public String toString() { return name; }
}
--- rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Venue {
    name: String,
    capacity: u32,
    sold: u32,
}

impl Venue {
    pub fn new(name: &str, capacity: u32) -> Self {
        Self { name: name.to_owned(), capacity, sold: 0 }
    }

    pub const fn available(&self) -> u32 { self.capacity - self.sold }

    pub const fn sell(&mut self, quantity: u32) -> Result<u32, SaleError> {
        // ... devuelve un error en lugar de lanzarlo
    }
}

impl fmt::Display for Venue { /* ... */ }
```

El [`Venue`](../../crates/basics/src/structs.rs#L9-L20 "pub struct Venue") completo y su [`impl`](../../crates/basics/src/structs.rs#L22-L95 "impl Venue {") muestran cada pieza:

- **Constructor.** [`Venue::new`](../../crates/basics/src/structs.rs#L23-L34 "pub fn new") es una *función asociada*: no recibe `self` y se llama con `Venue::new(...)`, como un método estático. `new` es solo una convención. `Self` es un alias del tipo que se está implementando, y `capacity` a secas equivale a `capacity: capacity`.
- **Métodos.** El primer parámetro dice cómo usa el método el valor:

  | Receptor | Significa | Ejemplo |
  |----------|-----------|---------|
  | `&self` | Lo lee prestado | [`available`](../../crates/basics/src/structs.rs#L42-L46 "pub const fn available") |
  | `&mut self` | Lo modifica prestado | [`sell`](../../crates/basics/src/structs.rs#L54-L82 "pub const fn sell") |
  | `self` | Se lo queda y el original deja de existir | [`renamed`](../../crates/basics/src/structs.rs#L84-L94 "pub fn renamed") |

  Para llamar a un método que modifica, la variable tiene que ser `let mut venue`.
- **Visibilidad.** Todo es privado al módulo salvo lo marcado con `pub`. Los campos de `Venue` no llevan `pub`, así que fuera de su módulo solo se tocan a través de sus métodos.
- **`derive`.** `#[derive(Debug, Clone, PartialEq)]` le pide al compilador que escriba `Debug` (lo que imprime `{:?}`), `clone()` y `==`. Es lo que en Java generaría el IDE, o un `record`, pero se mantiene solo cuando añades campos.
- **`Display`.** La [implementación de `Display`](../../crates/basics/src/structs.rs#L97-L103 "impl fmt::Display for Venue") es el `toString()` pensado para personas, y habilita `{}` y `to_string()`.
- **Actualizar una copia.** En `renamed`, `..self` rellena los campos que no se escriben a partir de otro valor.

Dos variantes de `struct` más:

- **Tupla con nombre**, como [`SeatNumber(pub u16)`](../../crates/basics/src/structs.rs#L105-L109 "pub struct SeatNumber"). Con un único campo se llama *newtype*: ocupa lo mismo que un `u16`, pero el compilador no deja pasar una cantidad donde se espera un número de butaca. El capítulo 05 lo usa para los identificadores.
- **Con valores por defecto**: [`SalesByChannel`](../../crates/basics/src/structs.rs#L111-L128 "pub struct SalesByChannel") deriva `Default`, y `SalesByChannel::default()` pone todos los contadores a cero, como un constructor sin argumentos.

> [!IMPORTANT]
> **No hay herencia.** Ningún `struct` extiende a otro. Lo que en Java resolverías con una clase base se resuelve con **composición** (un `struct` que contiene otro) y con **traits** (comportamiento compartido). Tampoco hay `null`, ni constructores sobrecargados, ni objetos con identidad: dos `Venue` con los mismos campos son iguales si derivan `PartialEq`.

## Enums con datos

Un `enum` de Java es una lista fija de constantes. En Rust cada variante puede llevar **sus propios datos**, distintos de los de las demás. [`TicketKind`](../../crates/basics/src/enums.rs#L7-L23 "pub enum TicketKind") tiene una variante sin datos, otra con una edad y otra con un `bool`, y [`price`](../../crates/basics/src/enums.rs#L26-L48 "pub const fn price") calcula el precio con un `match` que desmonta cada variante:

```rust,ignore
match self {
    Self::General => base_cents,
    Self::Reduced { age } if age < 12 => base_cents / 2,   // condición (guard)
    Self::Reduced { .. } => base_cents / 10 * 8,          // `..` ignora los campos
    Self::Vip { lounge: true } => base_cents * 3,
    Self::Vip { lounge: false } => base_cents * 2,
}
```

Cuando solo interesa una variante, `if let` evita escribir el `match` entero:

```rust,run
#[derive(Debug)]
enum TicketKind {
    General,
    Vip { lounge: bool },
}

fn main() {
    let kind = TicketKind::Vip { lounge: true };
    if let TicketKind::Vip { lounge } = kind {
        println!("VIP, con acceso a la sala: {lounge}");
    }
    println!("{:?}", TicketKind::General);
}
```

El capítulo 03 construye el modelo de Taquilla con enums así, y el estado de una reserva es uno de ellos.

## Sin null: `Option`

Rust no tiene `null`. Un valor que puede faltar es un `Option<T>`, un enum de la biblioteca estándar con dos variantes: `Some(valor)` y `None`. No puedes usar el valor sin comprobar antes cuál de las dos tienes, así que el `NullPointerException` desaparece como categoría de error.

[`cheapest`](../../crates/basics/src/enums.rs#L77-L97 "pub fn cheapest") devuelve el precio más barato, o `None` si la lista está vacía. [`cheapest_message`](../../crates/basics/src/enums.rs#L99-L113 "pub fn cheapest_message") lo consume con `let ... else`: si el patrón encaja, enlaza el valor; si no, ejecuta el `else`, que tiene que salir de la función.

```rust,run
fn main() {
    let prices = [4_500, 2_000];
    let first: Option<&u32> = prices.first();

    match first {
        Some(price) => println!("Primer precio: {price}"),
        None => println!("Sin precios"),
    }

    let fallback = [].first().copied().unwrap_or(0_u32);  // valor por defecto
    assert_eq!(fallback, 0);
}
```

> [!CAUTION]
> `unwrap()` saca el valor de un `Option` y **provoca un pánico** si es `None`. Está bien en tests y ejemplos; en código de producción, usa `match`, `if let`, `let ... else`, `unwrap_or` o `?`.

## Sin excepciones: `Result`

Rust tampoco tiene excepciones. Una operación que puede fallar devuelve `Result<T, E>`: `Ok(valor)` o `Err(error)`. El error forma parte de la firma, como una *checked exception*, pero es un valor normal que se devuelve, se guarda o se transforma.

- [`Venue::sell`](../../crates/basics/src/structs.rs#L54-L82 "pub const fn sell") devuelve `Result<u32, SaleError>`, y [`SaleError`](../../crates/basics/src/enums.rs#L51-L63 "pub enum SaleError") es un enum con los motivos posibles.
- [`parse_kind`](../../crates/basics/src/enums.rs#L115-L146 "pub fn parse_kind") interpreta lo que se teclea en taquilla, y su `?` devuelve el error en cuanto aparece, sin escribir el `match`.

```rust,run
fn main() {
    let typed = ["3", "tres"];
    for text in typed {
        match text.parse::<u32>() {
            Ok(quantity) => println!("{quantity} entradas"),
            Err(error) => println!("«{text}» no es un número: {error}"),
        }
    }
}
```

Para los errores que son fallos de programación (un índice imposible, un estado que no debería existir) está `panic!`, que detiene el hilo. No se captura como una excepción. El capítulo 04 trata los errores a fondo.

## Traits: las interfaces de Rust

Un trait declara métodos que un tipo puede implementar, con implementaciones por defecto si quieres, igual que una `interface` de Java. [`Priced`](../../crates/basics/src/traits.rs#L7-L21 "pub trait Priced") exige `price_cents` y da gratis `price_with_fee`. [`Ticket` lo implementa](../../crates/basics/src/traits.rs#L32-L36 "impl Priced for Ticket") con la regla de su tipo de entrada, y [`Merchandise`](../../crates/basics/src/traits.rs#L47-L56 "impl Priced for Merchandise") sustituye el método por defecto porque el merchandising no paga comisión.

[`basket_total`](../../crates/basics/src/traits.rs#L58-L79 "pub fn basket_total") recibe `&[&dyn Priced]`, una lista de referencias a *cualquier* tipo que implemente `Priced`, como un `List<Priced>` de Java.

> [!IMPORTANT]
> **Un trait se implementa en un bloque aparte.** En Java, una clase declara sus interfaces en su cabecera (`implements Priced`), y no puedes añadir una interfaz a `String`. En Rust el `impl Priced for Ticket` va donde quieras dentro del crate, y puedes implementar tus traits para tipos ajenos, incluidos `u32` o `String`. Los traits de la biblioteca estándar (`Display`, `Debug`, `Clone`, `PartialEq`, `Default`...) son la forma de enchufarse al lenguaje: `{}` funciona con cualquier tipo que implemente `Display`. El capítulo 05 explica genéricos, `dyn` y las reglas de coherencia.

## Macros del primer día

El `!` indica que es una macro, que genera código al compilar.

| Macro | Para qué |
|-------|----------|
| `println!`, `print!`, `eprintln!` | Escribir en la salida estándar o en la de error |
| `format!` | Construir un `String` con el mismo formato |
| `vec!` | Crear un `Vec` con valores: `vec![1, 2, 3]` |
| `assert!`, `assert_eq!`, `assert_ne!` | Comprobar en tests y doctests |
| `panic!` | Detener el hilo ante un fallo de programación |
| `todo!`, `unimplemented!` | Dejar una función por escribir: compila y entra en pánico si se ejecuta |
| `dbg!` | Imprimir una expresión con su fichero y línea, y devolverla |

## Módulos y `use`

Cada fichero es un módulo. [`lib.rs`](../../crates/basics/src/lib.rs#L18 "pub mod control_flow") los declara con `pub mod`, y otro fichero importa lo que necesita con `use`, como [`structs.rs`](../../crates/basics/src/structs.rs#L7 "use crate::enums::SaleError"): `crate::` es la raíz del crate actual y `std::` la biblioteca estándar. Es el `import` de Java, con la diferencia de que los módulos se declaran explícitamente en lugar de deducirse de las carpetas. El capítulo 07 lo explica con detalle.

## Sintaxis que verás antes de que se explique

Los capítulos siguientes usan cuatro piezas antes de dedicarles su propio capítulo. Con reconocerlas basta por ahora.

```rust,run
fn main() {
    // <T>: un tipo con un hueco. `Vec<u32>` se lee «un Vec de u32».
    let prices: Vec<u32> = vec![1_500, 2_000, 4_500];
    let cheapest: Option<&u32> = prices.iter().min();

    // Turbofish `::<T>`: le dice el tipo a una función genérica
    // cuando el compilador no puede deducirlo.
    let quantity = "3".parse::<u32>().unwrap_or(1);

    // Closure: una función anónima. `|price|` es su parámetro.
    let with_fee: Vec<u32> = prices.iter().map(|price| price + 50).collect();

    // `::` separa los niveles de una ruta: módulo, tipo, función.
    let longest = std::cmp::max(prices.len(), with_fee.len());

    println!("{cheapest:?} {quantity} {with_fee:?} {longest}");
}
```

| Lo que ves | Cómo se lee | Parecido en Java | Capítulo |
|------------|-------------|------------------|----------|
| `Vec<u32>`, `Option<&u32>`, `Result<T, E>` | Un tipo genérico con sus parámetros | `List<Integer>`, `Optional<T>` | 05 |
| `parse::<u32>()`, `collect::<Vec<_>>()` | *Turbofish*: se elige el tipo en la llamada. `_` significa «dedúcelo tú» | `Collections.<String>emptyList()` | 05, 06 |
| `\|price\| price + 50`, `\|\| valor` | *Closure* con uno o con ningún parámetro | `price -> price + 50`, `() -> valor` | 06 |
| `std::cmp::max`, `Venue::new`, `TicketKind::Vip` | Una ruta: el `::` hace de `.` entre paquetes, clases y miembros estáticos | `java.lang.Math.max`, `Venue.create` | 07 |
| `#[derive(Debug)]`, `#[test]`, `#[must_use]` | Un atributo sobre el elemento siguiente | `@Override`, `@Test` | 01, 03 |
| `fn f(x: impl Into<String>)` | «Cualquier tipo que implemente este trait» | `<T extends CharSequence>` | 05 |

## Qué queda para los siguientes capítulos

Este capítulo ha usado algunas piezas sin explicarlas del todo. Están aquí a propósito, para que las reconozcas:

| Lo que has visto | Qué es | Capítulo |
|------------------|--------|----------|
| `&` en `&str`, `&[u32]` o `&self` | Un préstamo: usar un valor sin quedárselo | 02 |
| `clone()` explícito en `String` | Los valores se mueven en lugar de copiarse | 02 |
| `'static` en `&'static str` | Un *lifetime*: cuánto vive un préstamo | 08 |
| `?` | Propagar un error al llamante | 04 |
| `iter()`, `enumerate()` | Iteradores | 06 |
| `dyn Priced` | Despacho dinámico frente a genéricos | 05 |

## El recorrido completo

El ejemplo [`tour`](../../crates/basics/examples/tour.rs#L8-L63 "fn main") usa todos los módulos de `taquilla-basics` en un único programa. Léelo de arriba abajo después del capítulo: si entiendes cada línea, estás listo para el 01.

## Pruébalo tú

```bash
git clone https://github.com/vmvalle/taquilla-rs && cd taquilla-rs
cargo run -p taquilla-basics --example tour   # recorre todo el capítulo
cargo test -p taquilla-basics                 # tests, doctests y los ejemplos de esta página
cargo doc -p taquilla-basics --open           # la documentación, con este capítulo dentro
```

Experimentos recomendados:

1. En [`total_seats`](../../crates/basics/src/variables.rs#L17-L33 "pub fn total_seats"), quita el `mut` de `total` y lee el error.
2. Borra la rama `_ => "adult"` de [`age_band`](../../crates/basics/src/control_flow.rs#L4-L24 "pub const fn age_band"): el compilador te dirá exactamente qué edades faltan.
3. Añade una variante `Press` a `TicketKind` y compila: cada `match` que no la contempla deja de compilar. Así de seguro es añadir un caso en Rust.
4. Cambia `u64::from(sold)` por `sold` en `weekly_summary` y lee el error `E0308`.
5. Escribe un test que llame a `add_sold(u16::MAX, 1)` usando `+` en lugar de `checked_add`, ejecútalo con `cargo test` y observa el pánico por desbordamiento.

## Comprueba lo que sabes

```quiz
? ¿Qué ocurre con `let total = 0; total += 1;`?
- [ ] Compila: `total` pasa a valer 1
- [x] No compila: `total` es inmutable porque no se declaró con `mut`
- [ ] Compila con un aviso
> Las variables son inmutables por defecto. El error es E0384 y el propio compilador sugiere añadir `mut`.

? ¿Qué devuelve `fn fee(price: u32) -> u32 { price / 10 }`?
- [x] La décima parte del precio: la última expresión sin `;` es el valor de la función
- [ ] Nada: falta `return`
- [ ] No compila: falta un `;`
> El cuerpo es un bloque, y un bloque vale lo que su última expresión. `return` solo hace falta para salir antes.

? Tienes `let price: u32 = 4_500;`. ¿Cómo obtienes un `u64` sin riesgo de perder información?
- [ ] `let total: u64 = price;`
- [x] `let total = u64::from(price);`
- [ ] `let total = price as u8 as u64;`
> Rust no amplía números de forma implícita. `From` solo existe cuando la conversión no pierde nada; `as` puede truncar sin avisar.

? ¿Cuánto vale `"Señ".len()`?
- [ ] 3
- [x] 4
- [ ] Depende de la plataforma
> `len()` cuenta bytes de UTF-8, y la `ñ` ocupa dos. Para contar caracteres, `chars().count()`.

? ¿Qué es lo más parecido en Rust a una clase de Java?
- [ ] Un `enum`
- [ ] Un trait
- [x] Un `struct` con sus bloques `impl`, más los traits que implementa
> Los datos van en el `struct`, el comportamiento en `impl` y los contratos compartidos en traits. No hay herencia.

? Un método declarado como `fn sell(&mut self, quantity: u32)`...
- [ ] Consume el valor y ya no se puede usar después
- [x] Modifica el valor a través de un préstamo mutable
- [ ] Solo puede leer el valor
> `&self` lee, `&mut self` modifica y `self` consume. Para llamarlo, la variable debe ser `let mut`.

? ¿Cómo representa Rust un precio que puede no existir?
- [ ] Con `null`
- [ ] Con -1
- [x] Con `Option<u32>`: `Some(precio)` o `None`
> No existe `null`. `Option` obliga a tratar el caso `None` antes de usar el valor.

? Añades una variante nueva a un `enum`. ¿Qué pasa con los `match` que no la tienen en cuenta?
- [ ] Ejecutan la primera rama
- [ ] Lanzan una excepción en ejecución
- [x] Dejan de compilar, salvo que tengan una rama `_`
> `match` es exhaustivo. El compilador señala cada sitio que hay que revisar.
```

## Autoevaluación

- [ ] `cargo run -p taquilla-basics --example tour` se ejecuta y entiendo cada línea de `tour.rs`.
- [ ] Sé cuándo usar `let`, `let mut`, *shadowing*, `const` y `static`.
- [ ] Sé elegir entre `i32`, `u32`, `u64`, `usize` y `f64`, y qué pasa al desbordar un entero.
- [ ] Sé convertir números con `From`, `TryFrom` y `as`, y por qué `as` es el último recurso.
- [ ] Sé por qué una función devuelve su última expresión y qué cambia un `;`.
- [ ] Sé recorrer rangos y colecciones con `for` y escribir un `match` exhaustivo.
- [ ] Sé cuándo recibir `&str` y cuándo devolver `String`.
- [ ] Sé escribir un `struct` con constructor, métodos `&self`/`&mut self` e `impl Display`.
- [ ] Sé usar `Option` y `Result` en lugar de `null` y excepciones.

## Trampas habituales

- Escribir `;` después de la expresión que debía devolver la función: el error E0308 dice que se esperaba un tipo y se encontró `()`.
- Esperar que un `u32` se convierta solo en `u64`, o mezclar `i32` y `usize` al indexar: hay que convertir siempre.
- Usar `f64` para dinero.
- Indexar texto como en Java (`s[0]`, `s.charAt(i)`): se trabaja con `chars()` o con `&s[inicio..fin]` en límites de carácter.
- Repartir `unwrap()` por todo el código: cada uno es un pánico en potencia.
- Buscar `extends` o un constructor por defecto: en Rust se compone y se deriva `Default`.

## Para profundizar

- *The Rust Programming Language*, capítulos 3 (conceptos comunes), 5 (structs), 6 (enums y `match`) y 8.2 (texto).
- *Rust by Example*: [Primitives](https://doc.rust-lang.org/rust-by-example/primitives.html), [Flow of control](https://doc.rust-lang.org/rust-by-example/flow_control.html) y [Custom types](https://doc.rust-lang.org/rust-by-example/custom_types.html).
- Rustlings: `variables`, `functions`, `if`, `primitive_types`, `structs`, `enums`, `strings`.

---

Anterior: — · [Índice](README.md) · Siguiente: [01 · Entorno, Cargo y workspace](01-entorno-cargo.md)
