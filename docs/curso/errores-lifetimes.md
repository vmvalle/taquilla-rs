# Errores de lifetimes y de estado compartido provocados a propósito

Seis errores del compilador y un `panic` en ejecución relacionados con *lifetimes* y punteros inteligentes, con el mensaje real y su arreglo. Acompaña al capítulo [08 · Lifetimes y estado compartido](08-lifetimes-estado-compartido.md).

> [!NOTE]
> Este fichero también es documentación del crate `taquilla-domain` (módulo `lifetime_errors`). Cada bloque `compile_fail` se compila en `cargo test` y **debe fallar con el código de error indicado**; cada arreglo debe compilar y ejecutarse.

## 1. Una referencia que sobrevive a su valor (E0597)

```rust,compile_fail,E0597
fn main() {
    let city;
    {
        let typed = String::from("Madrid");
        city = typed.as_str();
    }
    println!("{city}");
}
```

```text
error[E0597]: `typed` does not live long enough
 --> a.rs:5:16
  |
4 |         let typed = String::from("Madrid");
  |             ----- binding `typed` declared here
5 |         city = typed.as_str();
  |                ^^^^^ borrowed value does not live long enough
6 |     }
  |     - `typed` dropped here while still borrowed
7 |     println!("{city}");
  |                ---- borrow later used here
```

**Qué pasa.** `typed` se libera al cerrar el bloque, pero `city` apunta dentro de él y se usa después. En Java el recolector de basura mantendría vivo el texto mientras alguien lo referencie. En Rust el valor muere al salir de su ámbito, y el compilador rechaza cualquier referencia que intente sobrevivirle: es la *referencia colgante* que en C provocaría un fallo aleatorio.

**Arreglo.** Que el valor viva lo suficiente o que `city` sea dueña de su texto.

```rust
fn main() {
    let city: String;
    {
        let typed = String::from("Madrid");
        city = typed; // se mueve: ahora `city` es la dueña
    }
    println!("{city}");
}
```

## 2. Devolver un préstamo de una variable local (E0515)

```rust,compile_fail,E0515
fn shout(city: &str) -> &str {
    let upper = city.to_uppercase();
    &upper
}

fn main() {
    println!("{}", shout("Madrid"));
}
```

```text
error[E0515]: cannot return reference to local variable `upper`
 --> a.rs:3:5
  |
3 |     &upper
  |     ^^^^^^ returns a reference to data owned by the current function
```

**Qué pasa.** `upper` es un `String` nuevo que se libera al terminar `shout`. Por la elisión, la firma promete que el resultado apunta dentro de `city`, y no es así.

**Arreglo.** Si la función crea datos nuevos, devuelve un valor con dueño. Si a veces puede devolver la entrada sin cambios, `Cow` evita la copia en ese caso, como hace [`Query::text`](../../crates/domain/src/query.rs#L56-L69 "pub fn text").

```rust
use std::borrow::Cow;

fn shout(city: &str) -> Cow<'_, str> {
    if city.chars().any(char::is_lowercase) {
        Cow::Owned(city.to_uppercase()) // hay que crear texto nuevo
    } else {
        Cow::Borrowed(city) // ya estaba en mayúsculas: sin copia
    }
}

fn main() {
    assert_eq!(shout("Madrid"), "MADRID");
    assert!(matches!(shout("BCN"), Cow::Borrowed(_)));
}
```

## 3. Un struct con una referencia sin lifetime (E0106)

```rust,compile_fail,E0106
struct Query {
    city: Option<&str>,
}

fn main() {
    let q = Query { city: Some("Madrid") };
    println!("{:?}", q.city);
}
```

```text
error[E0106]: missing lifetime specifier
 --> a.rs:2:18
  |
2 |     city: Option<&str>,
  |                  ^ expected named lifetime parameter
  |
help: consider introducing a named lifetime parameter
  |
1 ~ struct Query<'a> {
2 ~     city: Option<&'a str>,
  |
```

**Qué pasa.** En una función, la elisión deduce los lifetimes. En un struct no hay nada de donde deducirlos: el tipo debe declarar que contiene un préstamo y de qué vida.

**Arreglo.** El que propone el compilador, como en [`Query<'a>`](../../crates/domain/src/query.rs#L14-L32 "pub struct Query<'a>"). O, si el struct debe vivir por su cuenta, campos con dueño (`Option<String>`), como [`Filter`](../../crates/domain/src/catalog.rs#L19-L31 "pub struct Filter").

```rust
struct Query<'a> {
    city: Option<&'a str>,
}

fn main() {
    let q = Query { city: Some("Madrid") };
    println!("{:?}", q.city);
}
```

## 4. Dos referencias de entrada y una de salida (E0106)

```rust,compile_fail,E0106
fn longest(a: &str, b: &str) -> &str {
    if a.len() >= b.len() { a } else { b }
}

fn main() {
    println!("{}", longest("Madrid", "Sevilla"));
}
```

```text
error[E0106]: missing lifetime specifier
 --> a.rs:1:33
  |
1 | fn longest(a: &str, b: &str) -> &str {
  |               ----     ----     ^ expected named lifetime parameter
  |
  = help: this function's return type contains a borrowed value, but the signature does not say whether it is borrowed from `a` or `b`
help: consider introducing a named lifetime parameter
  |
1 | fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
  |           ++++     ++          ++          ++
```

**Qué pasa.** Las reglas de elisión solo deciden solas cuando hay una única referencia de entrada (o `&self`). Con dos, el compilador no adivina: quiere que la firma diga de cuál puede venir el resultado.

**Arreglo.** `'a` en las dos entradas y en la salida promete que el resultado vive lo que viva **la más corta** de las dos.

```rust
fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() { a } else { b }
}

fn main() {
    assert_eq!(longest("Madrid", "Sevilla"), "Sevilla");
}
```

## 5. Modificar el texto mientras una consulta lo mira (E0502)

```rust,compile_fail,E0502
use taquilla_domain::query::Query;

fn main() {
    let mut input = String::from("city:Madrid");
    let query = Query::parse(&input);
    input.clear();
    println!("{:?}", query.city);
}
```

```text
error[E0502]: cannot borrow `input` as mutable because it is also borrowed as immutable
 --> a.rs:6:5
  |
5 |     let query = Query::parse(&input);
  |                              ------ immutable borrow occurs here
6 |     input.clear();
  |     ^^^^^^^^^^^^^ mutable borrow occurs here
7 |     println!("{:?}", query.city);
  |                      ---------- immutable borrow later used here
```

**Qué pasa.** `Query<'a>` toma prestado `input`. Mientras la consulta se use, nadie puede modificar el texto: si `clear` liberara o moviera los bytes, `query.city` apuntaría a basura. Es el mismo error del capítulo 02, ahora a través de un struct con lifetime.

**Arreglo.** Terminar de usar la consulta antes de modificar el texto, o convertirla a un tipo con dueño con [`Filter::try_from`](../../crates/domain/src/query.rs#L80-L94 "impl TryFrom<Query<'_>> for Filter").

```rust
use taquilla_domain::catalog::Filter;
use taquilla_domain::query::Query;

fn main() {
    let mut input = String::from("city:Madrid");
    let filter = Filter::try_from(Query::parse(&input)).unwrap();
    input.clear(); // el filtro tiene su propia copia de "Madrid"
    assert_eq!(filter.city.as_deref(), Some("Madrid"));
}
```

## 6. `Rc` no puede cruzar hilos (E0277)

```rust,compile_fail,E0277
use std::rc::Rc;
use std::thread;

fn main() {
    let catalog = Rc::new(vec!["Noche de jazz", "Final de copa"]);
    let reader = Rc::clone(&catalog);
    let handle = thread::spawn(move || reader.len());
    println!("{}", handle.join().unwrap());
}
```

```text
error[E0277]: `Rc<Vec<&str>>` cannot be sent between threads safely
 --> a.rs:7:32
  |
7 |     let handle = thread::spawn(move || reader.len());
  |                  ------------- -------^^^^^^^^^^^^^
  |                  |             |
  |                  |             `Rc<Vec<&str>>` cannot be sent between threads safely
  |                  |             within this `{closure@a.rs:7:32: 7:39}`
  |                  required by a bound introduced by this call
  |
  = help: within `{closure@a.rs:7:32: 7:39}`, the trait `Send` is not implemented for `Rc<Vec<&str>>`
note: required because `reader` is used within this closure
note: required by a bound in `spawn`
```

**Qué pasa.** `Rc` cuenta sus dueños con un entero normal. Si dos hilos clonaran o soltaran el mismo `Rc` a la vez, el contador se corrompería. Por eso `Rc` no implementa `Send`, y `thread::spawn` exige que todo lo que se mueva al hilo lo sea. En Java este error aparecería en producción, como una condición de carrera; aquí no compila.

**Arreglo.** `Arc` (*atomic reference counted*) usa un contador atómico: un poco más caro, seguro entre hilos.

```rust
use std::sync::Arc;
use std::thread;

fn main() {
    let catalog = Arc::new(vec!["Noche de jazz", "Final de copa"]);
    let reader = Arc::clone(&catalog);
    let handle = thread::spawn(move || reader.len());
    assert_eq!(handle.join().unwrap(), 2);
}
```

## 7. Dos préstamos de un `RefCell` a la vez (`panic` en ejecución)

`RefCell` traslada las reglas de préstamo del compilador a la ejecución. Este código **compila**, pero falla al ejecutarse:

```rust,should_panic
use std::cell::RefCell;

fn main() {
    let seats = RefCell::new(vec![1, 2, 3]);
    let reading = seats.borrow();
    seats.borrow_mut().push(4);
    println!("{}", reading.len());
}
```

```text
thread 'main' panicked at a.rs:6:11:
RefCell already borrowed
```

**Qué pasa.** `borrow()` registra un préstamo compartido que dura mientras viva `reading`. `borrow_mut()` comprueba el registro, ve que hay un lector y hace `panic`. Es la misma regla de siempre (o varios lectores o un escritor), pero comprobada tarde.

**Arreglo.** Acortar el préstamo para que termine antes de pedir el mutable. Mejor aún: no usar `RefCell` si la estructura del programa permite que el compilador lo compruebe.

```rust
use std::cell::RefCell;

fn main() {
    let seats = RefCell::new(vec![1, 2, 3]);
    let before = seats.borrow().len(); // el préstamo termina en esta línea
    seats.borrow_mut().push(4);
    assert_eq!((before, seats.borrow().len()), (3, 4));
}
```
