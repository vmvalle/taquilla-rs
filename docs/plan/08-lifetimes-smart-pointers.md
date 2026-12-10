# 08 · Lifetimes y smart pointers

**Fase A · Lenguaje** · Tiempo estimado: 8-10 h · Dificultad para un dev Java: ★★★

## Objetivo

Leer y escribir anotaciones de lifetime, saber cuándo basta la elisión, elegir el puntero adecuado (`Box`, `Rc`, `Arc`) y la mutabilidad compartida correcta (`RefCell`, `Mutex`, `RwLock`).

## Conexión con Taquilla

Dos necesidades concretas:

1. Un parser de consultas de búsqueda (`"jazz ciudad:Madrid tipo:concierto"`) que devuelva trozos del texto original **sin copiarlos**.
2. Compartir el catálogo entre muchas tareas concurrentes en el servicio `catalog`. Es el ensayo general del estado compartido de Axum.

## Lectura mínima

1. Libro, capítulo 10 (sección de lifetimes) y capítulo 15 (smart pointers). Lee el capítulo 16 (concurrencia) hasta `Arc` y `Mutex`.
2. Rustlings: `lifetimes`, `smart_pointers`, `threads`.
3. Effective Rust, ítems 14 y 15 (entender lifetimes y el borrow checker) y 17 (cuidado con el estado compartido en paralelo).
4. Opcional: la sesión de *Crust of Rust* sobre lifetimes.

## Puente desde Java

| Java | Rust |
|------|------|
| Referencias que viven mientras alguien las alcance | Una referencia **no puede sobrevivir** al valor al que apunta; el lifetime lo expresa |
| `substring` copia (o comparte buffer según JVM) | `&str` es una vista sin copia, con lifetime atado al original |
| Todo objeto es compartible | `Rc<T>` (un hilo) y `Arc<T>` (varios hilos) para propiedad compartida explícita |
| `synchronized` protege **código** | `Mutex<T>` protege **datos**: no se accede al valor sin tomar el cerrojo |
| `ReentrantReadWriteLock` | `RwLock<T>` |
| `AtomicInteger` | `AtomicU32`, etc. |
| Referencias débiles | `Weak<T>`, para romper ciclos |

Un lifetime no cambia cuánto vive un valor; **describe** una relación para que el compilador la compruebe.

## Concepto → Taquilla

**Parser sin copias.** El resultado depende del texto de entrada, y el lifetime lo dice:

```rust
#[derive(Debug, Default, PartialEq)]
pub struct Consulta<'a> {
    pub palabras: Vec<&'a str>,
    pub ciudad: Option<&'a str>,
    pub tipo: Option<&'a str>,
}

pub fn parsear(entrada: &str) -> Consulta<'_> {
    let mut q = Consulta::default();
    for token in entrada.split_whitespace() {
        match token.split_once(':') {
            Some(("ciudad", v)) => q.ciudad = Some(v),
            Some(("tipo", v)) => q.tipo = Some(v),
            _ => q.palabras.push(token),
        }
    }
    q
}
```

`Consulta<'_>` significa «vive como máximo lo que viva `entrada`». Si intentas devolver la consulta después de liberar el `String` origen, no compila. Cuando necesites que sobreviva, conviértela a un tipo con dueño (`String`) o usa `Cow<'a, str>` para copiar solo si hace falta.

**Compartir el catálogo entre hilos.** `Arc` para propiedad compartida y `RwLock` porque hay muchas lecturas y pocas escrituras:

```rust
use std::sync::{Arc, RwLock};

pub type CatalogoCompartido = Arc<RwLock<Catalogo>>;

pub fn nuevo_compartido(c: Catalogo) -> CatalogoCompartido {
    Arc::new(RwLock::new(c))
}

fn demo(catalogo: CatalogoCompartido) {
    let lectores: Vec<_> = (0..4)
        .map(|i| {
            let c = Arc::clone(&catalogo);
            std::thread::spawn(move || {
                let guardia = c.read().expect("cerrojo envenenado");
                (i, guardia.items.len())
            })
        })
        .collect();

    for h in lectores {
        let (i, n) = h.join().expect("el hilo falló");
        println!("lector {i}: {n} espectáculos");
    }
}
```

Prueba a sustituir `Arc` por `Rc` y lee el error: `Rc<T>` no es `Send`, así que el compilador te impide cruzar hilos con él. Es la seguridad de hilos *en tiempo de compilación*.

Resumen de elección:

| Necesito... | Uso |
|-------------|-----|
| Un valor en el montón o un tipo recursivo | `Box<T>` |
| Un trait object | `Box<dyn Trait>` |
| Varios dueños, un solo hilo | `Rc<T>` |
| Varios dueños, varios hilos | `Arc<T>` |
| Mutar a través de una referencia compartida, un hilo | `RefCell<T>` |
| Lo mismo entre hilos | `Mutex<T>` o `RwLock<T>` |
| Un contador o bandera simple | tipos atómicos |

## Entregable

1. Implementa `parsear` y `Consulta<'a>`; conecta `Consulta` con el `Filtro` del módulo 06 (`impl From<Consulta<'_>> for Filtro`).
2. Tests: texto vacío, solo palabras, filtros repetidos (gana el último), claves desconocidas (se tratan como palabras).
3. Escribe `docs/lifetimes.md` con tres fragmentos que **no compilan** (referencia colgante, devolver préstamo de un local, struct con referencia sin lifetime) y cómo se arreglan.
4. Implementa `CatalogoCompartido` y un test con 8 hilos lectores y un hilo escritor que añade espectáculos. Comprueba que nunca hay interbloqueos ni pánicos.
5. Ejercicio de comparación: haz la misma prueba con `Mutex` y con `RwLock`, mide con `Instant` y anota la diferencia con muchas lecturas.
6. `git tag m08`.

## Autoevaluación

- [ ] Sabes leer `fn f<'a>(x: &'a str, y: &str) -> &'a str` y explicar qué promete.
- [ ] Sabes cuándo la elisión de lifetimes deduce el resultado y cuándo exige anotarlo.
- [ ] Sabes por qué `Arc<Mutex<T>>` aparece tanto y cuándo es señal de mal diseño.
- [ ] Entiendes qué es un `MutexGuard` y por qué se libera al salir de ámbito.
- [ ] Sabes qué es un ciclo de `Rc` y cómo se evita con `Weak`.

## Trampas habituales

- Rellenar de lifetimes por miedo al compilador. Si dudas, devuelve un valor con dueño.
- Guardar una referencia en un `struct` cuando bastaba con tomar propiedad.
- `Arc<Mutex<..>>` por todas partes: considera mensajes (canales) o cerrojos más finos.
- Mantener el guardia de un cerrojo durante operaciones lentas. En el módulo 09 verás un caso peor: mantenerlo a través de un `.await`.

---

Anterior: [07 · Módulos, tests y calidad](07-modulos-tests.md) · [Índice](README.md) · Siguiente: [09 · Async y Tokio](09-async-tokio.md)
