# 08 · Lifetimes y estado compartido

<!-- course: phase="A · Lenguaje" hours="8-10" summary="Lifetimes explícitos y elisión, Cow, punteros inteligentes y estado compartido entre hilos con Arc, Mutex y RwLock." -->

**Rama:** `feature/m08-lifetimes-shared-state` · **OpenSpec:** [`m08-lifetimes-shared-state`](../../openspec/changes/archive/2026-12-10-m08-lifetimes-shared-state/proposal.md) · **Plan original:** [módulo 08](../plan/08-lifetimes-smart-pointers.md)

## Qué vas a aprender

- Leer y escribir anotaciones de *lifetime*, y saber cuándo basta la elisión.
- Structs que toman prestado: `Query<'a>`.
- `Cow`: copiar solo cuando hace falta.
- Elegir puntero: `Box`, `Rc`, `Arc`, y su versión débil `Weak`.
- Mutabilidad compartida: `RefCell`, `Mutex`, `RwLock` y atómicos.
- Hilos con `thread::spawn` y con `thread::scope`.

## Puente desde Java

| Java | Rust |
|------|------|
| Una referencia mantiene vivo el objeto | Una referencia **no puede sobrevivir** al valor; el lifetime lo expresa |
| `substring` crea otro `String` | `&str` es una vista sin copia, atada al original |
| Todo objeto se puede compartir | `Rc<T>` (un hilo) y `Arc<T>` (varios) hacen explícita la propiedad compartida |
| `synchronized` protege **código** | `Mutex<T>` protege **datos**: no hay forma de tocar el valor sin el cerrojo |
| `ReentrantReadWriteLock` | `RwLock<T>` |
| `AtomicLong` | `AtomicU64` |
| `WeakReference` | `Weak<T>` |
| `ExecutorService` + `Future.get()` | `thread::spawn` + `JoinHandle::join()` |

Un lifetime **no cambia** cuánto vive un valor. Describe una relación entre referencias para que el compilador la compruebe.

## Qué es un *lifetime*

Un *lifetime* (una **vida**) es el tramo de código durante el cual una referencia es válida. Todas las referencias tienen uno desde el capítulo 02; hasta ahora el compilador los ha calculado sin que los vieras. Este capítulo trata los casos en los que hay que **ponerles nombre**.

No es un concepto de ejecución: un lifetime no reserva nada, no cuenta nada y no existe en el binario. Es una comprobación de compilación que responde a una pregunta: ¿puede esta referencia quedarse apuntando a algo que ya se liberó? En Java la pregunta no existe porque el recolector mantiene vivo todo lo referenciado. En C existe y nadie la comprueba.

```rust,compile_fail
fn main() {
    let longest_title;                         // ── vida de `longest_title` ──┐
    {                                          //                              │
        let title = String::from("Hamlet");    // ── vida de `title` ──┐       │
        longest_title = &title;                //                      │       │
    }                                          // ─────────────────────┘       │
    println!("{longest_title}");               // `title` ya no existe         │
}                                              // ─────────────────────────────┘
```

El compilador lo rechaza con el error E0597 (*`title` does not live long enough*): la referencia viviría más que el valor al que apunta.

Dentro de una función, el compilador ve las dos vidas y las compara solo. El problema aparece en las **firmas**: quien llama a una función solo ve su firma, no su cuerpo, y necesita saber de dónde sale la referencia que recibe. Ahí entran las anotaciones.

| Sintaxis | Se lee |
|----------|--------|
| `'a` | Un nombre para una vida, como `T` es un nombre para un tipo. Se pronuncia «a» o «tick a» |
| `&'a str` | Una referencia a texto que es válida durante `'a` |
| `fn f<'a>(x: &'a str) -> &'a str` | «El resultado es válido mientras lo sea `x`» |
| `struct Query<'a>` | «Este struct guarda referencias y no puede vivir más que ellas» |
| `'static` | La vida de todo el programa: literales de texto, constantes |

> [!TIP]
> Una anotación **no alarga ni acorta** la vida de nada. Solo describe una relación que ya existe, para que el compilador pueda comprobarla en cada llamada.

La segunda mitad del capítulo cambia de tema: qué hacer cuando un valor necesita **varios dueños**, o cuando varios hilos tienen que leerlo y modificarlo. Para eso están los punteros inteligentes y los cerrojos.

## Lifetimes: qué promete una firma

```rust
fn first_word(text: &str) -> &str
fn longest<'a>(a: &'a str, b: &'a str) -> &'a str
```

La primera promete que el resultado apunta dentro de `text`. No hace falta escribirlo: con una sola referencia de entrada, las **reglas de elisión** lo deducen. La segunda necesita la anotación, porque con dos entradas el compilador no adivina de cuál sale el resultado. `'a` es un nombre para «la vida más corta de `a` y `b`»: el resultado no se podrá usar cuando una de las dos haya muerto.

Las tres reglas de elisión:

1. Cada referencia de entrada recibe su propio lifetime.
2. Si hay exactamente una referencia de entrada, la salida recibe ese lifetime.
3. Si una de las entradas es `&self` o `&mut self`, la salida recibe el de `self`.

Si después de aplicarlas la salida sigue sin lifetime, el compilador pide que lo escribas (error E0106). El anexo [errores de lifetimes](errores-lifetimes.md) tiene ese y otros errores provocados, con el mensaje real y su arreglo. Todos se verifican en `cargo test`.

## Un parser que no copia

[`Query<'a>`](../../crates/domain/src/query.rs#L14-L32 "pub struct Query<'a>") es el resultado de interpretar lo que escribe una persona en el buscador: `noche city:Madrid kind:concert`.

```rust
pub struct Query<'a> {
    pub words: Vec<&'a str>,
    pub city: Option<&'a str>,
    pub kind: Option<&'a str>,
}
```

Cada `&'a str` apunta **dentro del texto original**. [`Query::parse`](../../crates/domain/src/query.rs#L35-L54 "pub fn parse") no copia ni un byte: `split_whitespace` y `split_once` devuelven *slices* del texto. El test [`pieces_point_into_the_input`](../../crates/domain/src/query.rs#L128-L135 "fn pieces_point_into_the_input") lo comprueba comparando direcciones de memoria.

El precio de no copiar es que la consulta queda atada al texto: mientras exista, el texto no se puede modificar ni liberar (error E0502 del [anexo](errores-lifetimes.md)). Cuando la consulta tiene que vivir más, se convierte en un tipo con dueño. Eso hace [`TryFrom<Query> for Filter`](../../crates/domain/src/query.rs#L80-L94 "impl TryFrom<Query<'_>> for Filter"): el `Filter` del capítulo 06 tiene `String`, no `&str`. El test [`the_filter_outlives_the_text`](../../crates/domain/src/query.rs#L167-L174 "fn the_filter_outlives_the_text") lo demuestra.

Es `TryFrom` y no `From` (como proponía el plan) porque `kind:opera` no es un tipo válido. Convertirlo en «cualquier tipo» en silencio devolvería resultados que nadie ha pedido. Para validar el nombre, `ShowKind` implementa ahora [`FromStr`](../../crates/domain/src/show.rs#L45-L55 "impl FromStr for ShowKind").

> [!IMPORTANT]
> **Préstamos guardados en structs.** En Java, un objeto guarda referencias a otros y el recolector de basura se ocupa de que sigan vivos. En Rust, un struct puede guardar préstamos solo si declara su lifetime, y el compilador garantiza que el struct no sobrevive a lo que presta. Sin coste en ejecución: `Query` son tres punteros y longitudes, sin contador de referencias ni recolector.

### `Cow`: copiar solo si hace falta

[`Query::text`](../../crates/domain/src/query.rs#L56-L69 "pub fn text") une las palabras libres. Con una sola palabra puede devolverla tal cual; con varias necesita crear un `String` nuevo. `Cow<'a, str>` (*clone on write*) expresa los dos casos en un tipo:

```rust
pub fn text(&self) -> Cow<'a, str> {
    match self.words.as_slice() {
        [] => Cow::Borrowed(""),
        [word] => Cow::Borrowed(word),
        words => Cow::Owned(words.join(" ")),
    }
}
```

Quien lo recibe lo usa como un `&str` (implementa `Deref<Target = str>`), y si necesita un `String` llama a `into_owned()`, que solo copia si era prestado. Fíjate también en los **patrones de slice**: `[]`, `[word]` y `words` distinguen cero, uno o varios elementos en un `match`.

## Punteros inteligentes

Un **puntero inteligente** es un `struct` que se usa como una referencia pero además es dueño de lo que apunta y añade un comportamiento: liberar la memoria al salir de ámbito (`Box`), contar cuántos dueños quedan (`Rc`, `Arc`) o vigilar quién lee y quién escribe (`RefCell`, `Mutex`). En Java no hacen falta porque todas las referencias son compartidas y el recolector lleva la cuenta. En Rust, la regla de «un solo dueño» del capítulo 02 es el caso normal, y estos tipos son las excepciones, cada una con su coste a la vista.

Hay dos preguntas independientes. La primera es **cuántos dueños** tiene el valor; la segunda, **quién puede modificarlo**. Por eso los tipos se combinan: `Arc<Mutex<T>>` es «varios dueños en varios hilos» más «modificable con un cerrojo».

| Necesito... | Uso | Coste |
|-------------|-----|-------|
| Un valor en el montón, un tipo recursivo o un `dyn Trait` | `Box<T>` | Una asignación |
| Varios dueños en un hilo | `Rc<T>` | Contador normal |
| Varios dueños en varios hilos | `Arc<T>` | Contador atómico |
| Una referencia que no mantiene vivo el valor | `Weak<T>` | Contador aparte |
| Mutar a través de una referencia compartida, un hilo | `RefCell<T>` | Comprobación en ejecución |
| Lo mismo entre hilos | `Mutex<T>`, `RwLock<T>` | Cerrojo del sistema operativo |
| Un contador o una bandera | `AtomicU64`, `AtomicBool`... | Instrucción atómica |

Ya has usado `Box<dyn PricingPolicy>` en el capítulo 05. `Rc`, `RefCell` y `Weak` aparecen sobre todo en estructuras con varios dueños dentro de un hilo, como un árbol cuyos hijos conocen a su padre:

```rust,run
use std::cell::RefCell;
use std::rc::{Rc, Weak};

struct Venue {
    name: String,
    zones: RefCell<Vec<Rc<Zone>>>,
}

struct Zone {
    name: String,
    // Débil: si fuera `Rc`, recinto y zona se mantendrían vivos el uno al otro
    // para siempre (un ciclo) y nunca se liberarían.
    venue: Weak<Venue>,
}

fn main() {
    let venue = Rc::new(Venue { name: "WiZink Center".into(), zones: RefCell::new(vec![]) });
    let floor = Rc::new(Zone { name: "floor".into(), venue: Rc::downgrade(&venue) });
    venue.zones.borrow_mut().push(Rc::clone(&floor));

    let parent = floor.venue.upgrade().map(|v| v.name.clone());
    println!("{} está en {:?}", floor.name, parent);
    println!("dueños de floor: {}, del recinto: {}", Rc::strong_count(&floor), Rc::strong_count(&venue));

    drop(venue);
    println!("tras liberar el recinto: {:?}", floor.venue.upgrade().map(|v| v.name.clone()));
}
```

> [!IMPORTANT]
> **La seguridad de hilos se comprueba al compilar.** Rust marca los tipos con dos *traits* automáticos: `Send` (se puede mover a otro hilo) y `Sync` (se puede compartir por referencia entre hilos). `Rc` y `RefCell` no los cumplen, y `thread::spawn` los exige. Usar un `Rc` desde dos hilos, que en Java sería una condición de carrera en producción, aquí es un error de compilación (E0277 en el [anexo](errores-lifetimes.md)).

## Compartir el catálogo entre hilos

El servicio de catálogo atenderá muchas peticiones a la vez: casi todas leen y muy pocas publican. [`SharedCatalog`](../../crates/domain/src/catalog.rs#L242-L261 "pub type SharedCatalog .. pub fn into_shared") combina las dos piezas necesarias:

```rust
pub type SharedCatalog = Arc<RwLock<Catalog>>;
```

```mermaid
flowchart LR
    subgraph hilos ["Hilos"]
        r1["lector 1<br/>Arc (clon)"]
        r2["lector 2<br/>Arc (clon)"]
        w["escritor<br/>Arc (clon)"]
    end
    subgraph heap ["Montón: un único valor compartido"]
        count["contador de dueños: 3"]
        lock["RwLock"]
        catalog["Catalog"]
        lock --> catalog
    end
    r1 -->|"read()"| lock
    r2 -->|"read()"| lock
    w -->|"write(): espera a que<br/>no haya lectores"| lock
```

Son dos capas con dos trabajos distintos, y se combinan porque ninguna hace el de la otra:

- **`Arc`**: varios hilos son dueños del mismo catálogo. `Arc::clone` no copia el catálogo, solo incrementa un contador.
- **`RwLock`**: muchos lectores a la vez o un único escritor. Para leer, `read()`; para escribir, `write()`.

El test [`eight_readers_and_one_writer_with_arc`](../../crates/domain/tests/shared_catalog.rs#L27-L76 "fn eight_readers_and_one_writer_with_arc") lanza ocho hilos que buscan mientras otro publica 50 espectáculos, y comprueba que ningún lector ve el catálogo a medias, que no hay interbloqueos ni pánicos y que al final todos los clones del `Arc` se han liberado.

### El guardia libera el cerrojo

`read()` y `write()` devuelven un **guardia** (`RwLockReadGuard`, `RwLockWriteGuard`). Se usa como una referencia al catálogo y, al salir de ámbito, libera el cerrojo. No hay `unlock()` que olvidar, como en un `try/finally` de Java, porque lo hace `Drop`.

```rust
// El guardia vive solo en esta sentencia: el cerrojo se toma para un insert.
assert!(catalog.write().expect("lock poisoned").insert(new_show(n)));
```

El escritor del test toma el cerrojo **en cada inserción**, no durante todo el bucle. Mantener un guardia mientras haces algo lento (leer un fichero, llamar a otro servicio) bloquea a todos los demás. En el capítulo 09 verás la versión peligrosa: mantenerlo durante un `.await`.

> [!NOTE]
> **Envenenamiento.** Si un hilo hace `panic` mientras tiene el cerrojo, el `Mutex` o `RwLock` queda *envenenado* y los siguientes `lock()` devuelven `Err`, porque los datos podrían haber quedado a medias. Por eso `lock()` devuelve `Result`. En un test, `expect` está bien; en un servicio, decide si los datos siguen siendo válidos (`PoisonError::into_inner`) o si es mejor reiniciar.

### Hilos con ámbito: sin `Arc`

`thread::spawn` exige que el closure sea `'static`: el hilo podría vivir más que la función que lo lanza, así que no puede tomar prestado nada de ella. De ahí el `Arc`. Pero si los hilos terminan antes de que acabe la función, `thread::scope` lo garantiza y permite prestar directamente ([`scoped_threads_borrow_without_arc`](../../crates/domain/tests/shared_catalog.rs#L78-L100 "fn scoped_threads_borrow_without_arc")):

```rust
let catalog = RwLock::new(Catalog::from_json(SEED)?);
thread::scope(|scope| {
    scope.spawn(|| catalog.read().unwrap().len()); // préstamo, sin Arc
});
```

## `Mutex` o `RwLock`: medido

El ejemplo [`lock_contention`](../../crates/domain/examples/lock_contention.rs) ejecuta la misma carga con los dos cerrojos: ocho hilos hacen 20 000 búsquedas cada uno mientras otro publica 100 espectáculos. El código es el mismo para ambos gracias a un *trait* genérico, [`CatalogLock`](../../crates/domain/examples/lock_contention.rs#L26-L32 "trait CatalogLock"), que cada cerrojo implementa, y el total de búsquedas se cuenta con un `AtomicU64` sin cerrojo.

```bash
cargo run --release -p taquilla-domain --example lock_contention
```

Resultado en el contenedor donde se escribió el curso (4 CPU, compilación `--release`):

```text
8 readers x 20000 searches, 1 writer x 100 inserts, 4 CPUs
Mutex      1662.2 ms        96257 searches/s
RwLock      115.0 ms      1390857 searches/s
Mutex      1638.4 ms        97655 searches/s
RwLock       56.0 ms      2856582 searches/s
```

Con muchas lecturas cortas, `RwLock` es entre 15 y 30 veces más rápido: los lectores no se esperan entre sí. Con un `Mutex`, cada búsqueda espera su turno y los hilos pasan más tiempo cediéndose el cerrojo que buscando. Las cifras exactas dependen de la máquina; repite la medida en la tuya.

> [!TIP]
> `RwLock` no siempre gana. Si casi todo son escrituras, o la sección crítica es tan corta que el coste del cerrojo domina, un `Mutex` (más simple) puede ser igual o mejor. Y si `Arc<Mutex<...>>` aparece por todas partes, plantéate otro diseño: un único dueño que recibe mensajes por un canal (capítulo 09) o cerrojos más finos.

## Pruébalo tú

```bash
git switch feature/m08-lifetimes-shared-state
cargo test -p taquilla-domain query
cargo test -p taquilla-domain --test shared_catalog
cargo test -p taquilla-domain --doc lifetime_errors
cargo run --release -p taquilla-domain --example lock_contention
```

Experimentos:

1. Devuelve `Query<'static>` desde una función que parsea un `String` local. Lee el error.
2. En el test de hilos, cambia `Arc` por `Rc`.
3. En el escritor, toma `catalog.write()` una vez **fuera** del bucle y mide cuánto tardan los lectores.
4. En `lock_contention`, quita el `thread::sleep` del escritor. ¿Cambia la diferencia entre los cerrojos?

## Comprueba lo que sabes

```quiz
? ¿Qué promete `fn longest<'a>(a: &'a str, b: &'a str) -> &'a str`?
- [ ] Que `a` y `b` viven lo mismo
- [x] Que el resultado se puede usar mientras vivan tanto `a` como `b`
- [ ] Que el resultado vive para siempre
> `'a` se ajusta a la vida más corta de las dos entradas.

? ¿Por qué `Query::parse` no necesita escribir `'a` en su firma?
- [x] Porque hay una sola referencia de entrada y la elisión asigna su lifetime a la salida
- [ ] Porque `Query` no contiene referencias
- [ ] Porque `parse` copia el texto
> Regla 2 de la elisión. La firma completa sería `fn parse<'a>(input: &'a str) -> Query<'a>`.

? ¿Cuándo `Cow::into_owned()` copia el texto?
- [ ] Siempre
- [x] Solo si el `Cow` era `Borrowed`
- [ ] Nunca
> Si ya era `Owned`, devuelve el `String` que tenía, sin copiar.

? ¿Por qué el test de hilos usa `Arc` y no `Rc`?
- [ ] Porque `Arc` es más rápido
- [x] Porque `Rc` no es `Send` y `thread::spawn` exige poder mover el valor a otro hilo
- [ ] Porque `Rc` no se puede clonar
> El contador de `Rc` no es atómico. El compilador impide usarlo entre hilos.

? ¿Qué libera el cerrojo de un `RwLock`?
- [ ] Una llamada a `unlock()`
- [x] Que el guardia devuelto por `read()` o `write()` salga de ámbito
- [ ] El recolector de basura
> El guardia implementa `Drop`. No hay forma de olvidarse de liberar.
```

## Autoevaluación

- [ ] Sé leer `fn f<'a>(x: &'a str, y: &str) -> &'a str` y explicar qué promete.
- [ ] Sé cuándo la elisión deduce el lifetime del resultado y cuándo exige anotarlo.
- [ ] Sé por qué `Arc<Mutex<T>>` aparece tanto y cuándo es señal de mal diseño.
- [ ] Entiendo qué es un guardia de cerrojo y por qué se libera al salir de ámbito.
- [ ] Sé qué es un ciclo de `Rc` y cómo se evita con `Weak`.

## Trampas habituales

- Llenar el código de lifetimes por miedo al compilador. Si dudas, devuelve un valor con dueño.
- Guardar una referencia en un struct cuando bastaba con tomar propiedad.
- `Arc<Mutex<...>>` por todas partes: considera canales o cerrojos más finos.
- Mantener el guardia de un cerrojo durante operaciones lentas.
- `RefCell` para esquivar el *borrow checker*: el error llega igual, pero en ejecución.

## Para profundizar

- *The Rust Programming Language*, capítulos 10.3 (lifetimes), 15 (punteros inteligentes) y 16 (concurrencia).
- *Effective Rust*, ítems 14 (lifetimes), 15 (*borrow checker*) y 17 (estado compartido en paralelo).
- Mara Bos, *Rust Atomics and Locks*, capítulos 1 y 2.
- *Crust of Rust: Lifetime Annotations* (vídeo).
- Rustlings: `lifetimes`, `smart_pointers`, `threads`.

---

Anterior: [07 · Módulos, tests y documentación](07-modulos-tests.md) · [Índice](README.md) · Siguiente: [09 · Async con Tokio](09-async-tokio.md)
