# 06 · Colecciones, iteradores y serde

<!-- course: phase="A · Lenguaje" hours="6-8" summary="Vec, HashMap y BTreeSet, iteradores perezosos, los tres tipos de closure y JSON con serde: el catálogo en memoria." -->

**Rama:** `feature/m06-collections-serde` · **OpenSpec:** [`m06-collections-serde`](../../openspec/changes/archive/2026-12-10-m06-collections-serde/proposal.md) · **Plan original:** [módulo 06](../plan/06-colecciones-iteradores.md)

## Qué vas a aprender

- Elegir entre `Vec`, `HashMap`, `HashSet` y `BTreeSet`/`BTreeMap`.
- Encadenar iteradores **perezosos** y saber cuándo se ejecutan.
- Diferenciar `iter()`, `iter_mut()` e `into_iter()`.
- Los tres tipos de closure (`Fn`, `FnMut`, `FnOnce`) y cuándo hace falta `move`.
- Serializar el dominio a JSON con `serde`, controlando la forma exacta del documento.

## Puente desde Java

| Java | Rust |
|------|------|
| `ArrayList<T>` | `Vec<T>` |
| `HashMap<K,V>`, `HashSet<T>` | `HashMap<K,V>`, `HashSet<T>` (claves `Hash + Eq`) |
| `TreeMap`, `TreeSet` | `BTreeMap`, `BTreeSet` |
| `Stream<T>` | `Iterator<Item = T>`: perezoso y sin objetos intermedios |
| `Collectors.toList()` | `.collect::<Vec<_>>()` |
| `Collectors.groupingBy` | `entry(k).or_default().push(v)` |
| Lambdas (capturan variables *effectively final*) | Closures que capturan por referencia, por referencia mutable o por valor |
| Jackson + anotaciones | `serde` + `#[derive(Serialize, Deserialize)]` + atributos `#[serde(...)]` |

## Tres ideas antes de empezar

**Colecciones.** Son las de Java con otros nombres, y viven en `std::collections` (salvo `Vec`, que está siempre disponible). La diferencia es de *ownership*: una colección es **dueña** de sus elementos. Meter un valor lo mueve dentro, y al liberar la colección se liberan todos.

| Necesito... | Colección | Coste típico |
|-------------|-----------|--------------|
| Una lista ordenada por posición | `Vec<T>` | Acceso por índice O(1); añadir al final O(1) |
| Buscar por clave | `HashMap<K, V>` | O(1); sin orden |
| Buscar por clave y recorrer en orden | `BTreeMap<K, V>` | O(log n); ordenado por clave |
| Un conjunto sin duplicados | `HashSet<T>` / `BTreeSet<T>` | Como sus mapas |
| Una cola por los dos extremos | `VecDeque<T>` | O(1) en ambos extremos |

**Iteradores.** Un iterador es cualquier valor con un método `next()` que devuelve `Some(elemento)` o `None` cuando se acaba. Sobre esa única operación se construyen dos familias de métodos, y distinguirlas es la clave del capítulo:

```mermaid
flowchart LR
    source["Fuente<br/>shows.iter()"] --> a1["Adaptador<br/>.filter(...)"] --> a2["Adaptador<br/>.map(...)"] --> consumer["Consumidor<br/>.collect()"]
    consumer -. "pide un elemento con next()" .-> a2
    a2 -. "next()" .-> a1
    a1 -. "next()" .-> source
```

| | Adaptadores | Consumidores |
|-|-------------|--------------|
| Qué devuelven | Otro iterador | Un resultado final |
| Cuándo trabajan | **Nunca** por sí solos: son perezosos | Al llamarlos: tiran de la cadena elemento a elemento |
| Ejemplos | `map`, `filter`, `take`, `skip`, `zip`, `enumerate`, `flat_map`, `rev` | `collect`, `count`, `sum`, `min`, `max`, `find`, `any`, `all`, `fold`, un bucle `for` |
| En los `Stream` de Java | Operaciones intermedias | Operaciones terminales |

Cada elemento recorre la cadena entera antes de que se pida el siguiente. No se crea una lista después de `filter` y otra después de `map`.

**serde.** Es la biblioteca de serialización de Rust, y su nombre viene de *SERialize/DEserialize*. Hace el papel de Jackson con un diseño en dos mitades: tus tipos describen su forma una vez, y un crate aparte por formato sabe leer y escribir esa forma.

```mermaid
flowchart LR
    types["Tus tipos<br/>#[derive(Serialize, Deserialize)]"] <--> model(["Modelo de datos de serde<br/>mapas, secuencias, cadenas, números"])
    model <--> json["serde_json<br/>JSON"]
    model <--> other["otros crates<br/>YAML, TOML, variables de entorno"]
```

En el curso verás serde con JSON (aquí y en la API REST), con columnas `jsonb` de PostgreSQL (capítulo 11), con los eventos del bus (capítulo 14) y con variables de entorno (capítulo 16), siempre con los mismos `derive`.

## El catálogo

[`Catalog`](../../crates/domain/src/catalog.rs#L86-L96 "pub struct Catalog") guarda los espectáculos en tres colecciones:

```rust
pub struct Catalog {
    shows: Vec<Show>,                  // en orden de alta
    keys: Vec<SearchKey>,              // título y ciudad en minúsculas, misma posición
    by_id: HashMap<ShowId, usize>,     // id → posición en `shows`
}
```

- **`Vec<Show>`** conserva el orden y guarda los espectáculos contiguos en memoria: recorrerlos es lo más rápido que puede hacer una CPU.
- **`HashMap<ShowId, usize>`** convierte la búsqueda por id ([`find`](../../crates/domain/src/catalog.rs#L277-L281 "fn find")) en O(1). Guarda la **posición**, no una copia ni una referencia: un struct no puede contener referencias a sí mismo (lo verás en el capítulo 08).
- **`Vec<SearchKey>`** precalcula el título y la ciudad en minúsculas **una vez**, al insertar. Así una búsqueda no crea un `String` nuevo por cada espectáculo que visita. Es la optimización más rentable del módulo.

[`insert`](../../crates/domain/src/catalog.rs#L265-L275 "fn insert") mantiene las tres colecciones sincronizadas con la API `entry`, y [`from_shows`](../../crates/domain/src/catalog.rs#L105-L124 "pub fn from_shows") reserva la capacidad exacta con `with_capacity` antes de llenarlas: ni una realocación.

`Catalog` implementa el trait [`ShowRepository`](../../crates/domain/src/repository.rs#L12-L19 "pub trait ShowRepository") del capítulo 05, así que [`publish`](../../crates/domain/src/repository.rs#L86-L103 "pub fn publish") funciona con él sin cambiar una línea.

> [!NOTE]
> **Así evolucionó.** Ahora que `Show` lleva su propio `id`, `ShowRepository::insert` y `publish` reciben solo el espectáculo.

## Iteradores perezosos

[`search`](../../crates/domain/src/catalog.rs#L163-L190 "pub fn search") devuelve un iterador, no un `Vec`:

```rust
pub fn search(&self, filter: &Filter) -> impl Iterator<Item = &Show> + use<'_> {
    let kind = filter.kind;
    let city = filter.city.as_deref().and_then(search_key);
    let text = filter.text.as_deref().and_then(search_key);

    self.shows
        .iter()
        .zip(&self.keys)
        .filter(move |(show, _)| kind.is_none_or(|k| show.kind == k))
        .filter(move |(_, key)| city.as_deref().is_none_or(|c| key.city == c))
        .filter(move |(_, key)| text.as_deref().is_none_or(|t| key.title.contains(t)))
        .map(|(show, _)| show)
}
```

Llamar a `search` **no recorre nada**. Solo construye una cadena de adaptadores. El trabajo ocurre cuando alguien la consume con `collect`, `count`, `sum` o un `for`. Quien llama decide: contar sin crear ningún `Vec`, quedarse con los diez primeros con `take(10)` o recoger todo.

```rust,run
fn main() {
    let titles = ["Noche de jazz", "Final de copa", "Noche de terror"];
    let lazy = titles.iter().map(|t| {
        println!("  visitando {t}");
        t.len()
    });
    println!("Iterador creado, nada visitado todavía.");
    let first_two: Vec<usize> = lazy.take(2).collect();
    println!("Longitudes: {first_two:?} (el tercero nunca se visitó)");
}
```

Como en los `Stream` de Java, pero sin objetos intermedios en el montón: el compilador funde la cadena en un único bucle, igual de rápido que el que escribirías a mano.

Detalles del código:

- **`and_then(search_key)`** pasa a minúsculas cada criterio una sola vez y descarta los que están en blanco ([`search_key`](../../crates/domain/src/text.rs#L43-L50 "pub(crate) fn search_key")).
- **`zip`** recorre `shows` y `keys` en paralelo, por parejas.
- **`is_none_or`** expresa «sin criterio o se cumple»: `None` deja pasar todo.
- **`as_deref()`** convierte `Option<String>` en `Option<&str>` sin copiar.
- **`+ use<'_>`** declara que el iterador solo toma prestado `self`, no `filter`. Sin esa anotación, Rust 2024 asumiría que también depende de `filter`, y quien llama tendría que mantenerlo vivo. El test [`the_iterator_outlives_the_filter`](../../crates/domain/src/catalog.rs#L389-L397 "fn the_iterator_outlives_the_filter") lo comprueba. Los *lifetimes* se explican a fondo en el capítulo 08.

### `iter()`, `iter_mut()`, `into_iter()`

| Método | Produce | El original | Equivalente |
|--------|---------|-------------|-------------|
| `v.iter()` | `&T` | Sigue disponible | `for x in &v` |
| `v.iter_mut()` | `&mut T` | Sigue disponible y se modifica | `for x in &mut v` |
| `v.into_iter()` | `T` | **Consumido** | `for x in v` |

[`from_shows`](../../crates/domain/src/catalog.rs#L105-L124 "pub fn from_shows") usa `for show in shows`: consume el `Vec` recibido y **mueve** cada `Show` al catálogo, sin clonarlo.

## Closures: `Fn`, `FnMut` y `FnOnce`

Un closure de Java solo puede leer variables *effectively final*. En Rust el compilador decide cómo captura cada variable según lo que hagas con ella, y eso determina qué trait implementa el closure:

| Trait | Captura | Se puede llamar | Ejemplo |
|-------|---------|-----------------|---------|
| `Fn` | `&T` | Muchas veces, incluso a la vez | `\|s\| s.kind == kind` |
| `FnMut` | `&mut T` | Muchas veces, de una en una | `\|_\| count += 1` |
| `FnOnce` | `T` (por valor) | Una vez | `move \|\| drop(shows)` |

```rust,run
fn main() {
    let city = String::from("Madrid");

    // Fn: solo lee `city`.
    let is_local = |c: &str| c == city;
    println!("¿Sevilla es local? {}", is_local("Sevilla"));

    // FnMut: modifica `visits`, así que el closure debe ser `mut`.
    let mut visits = 0;
    let mut visit = || visits += 1;
    visit();
    visit();
    println!("visitas: {visits}");

    // FnOnce: entrega `city` a quien llama; después ya no la tiene.
    let give_away = move || city;
    let owned = give_away();
    println!("me quedé con {owned}");
    // give_away(); // error[E0382]: use of moved value
}
```

**`move`** obliga a capturar por valor aunque solo se lea. En [`search`](../../crates/domain/src/catalog.rs#L163-L190 "pub fn search") es imprescindible: `city` y `text` son variables locales que mueren al salir de la función, pero el iterador que las usa sobrevive. Sin `move` el compilador rechaza el código («closure may outlive the current function»). Lo mismo pasará al enviar closures a otros hilos o tareas en el capítulo 09.

> [!IMPORTANT]
> **El tipo del closure dice cómo captura.** En Java todas las lambdas son iguales para el compilador. En Rust, `Fn`, `FnMut` y `FnOnce` son traits distintos, y una función que recibe un closure declara cuál acepta. `sort_unstable_by_key` pide `FnMut` porque llama muchas veces; `thread::spawn` pide `FnOnce + Send + 'static` porque lo ejecuta una vez en otro hilo. El compilador comprueba que tu closure cumple, sin coste en ejecución.

## ¿Bucle o cadena de iteradores?

El plan pide reescribir un bucle como cadena, y al revés. El catálogo tiene un ejemplo de cada:

- [`total_places`](../../crates/domain/src/catalog.rs#L212-L223 "pub fn total_places") era un bucle doble con acumulador. Como cadena (`flat_map` + `map` + `sum`) se lee como la definición: «la suma del aforo de cada sesión de cada espectáculo». El test [`total_places_adds_every_session`](../../crates/domain/src/catalog.rs#L464-L477 "fn total_places_adds_every_session") compara las dos versiones.
- [`by_kind`](../../crates/domain/src/catalog.rs#L192-L203 "pub fn by_kind") agrupa con un bucle y `entry(..).or_default().push(..)`. La versión con `fold` existe, pero arrastra el mapa como acumulador y es más difícil de leer.

Regla práctica: cadena cuando cada paso es una transformación con nombre (`filter`, `map`, `sum`); bucle cuando hay estado mutable que se actualiza en cada vuelta o efectos laterales. Si una cadena pasa de cuatro o cinco pasos, extrae una función con nombre.

[`upcoming`](../../crates/domain/src/catalog.rs#L225-L239 "pub fn upcoming") combina ambos estilos: una cadena para aplanar y filtrar sesiones, y después `sort_unstable_by_key` y `truncate` sobre el `Vec`. La ordenación *unstable* es más rápida y no reserva memoria extra; solo puede cambiar el orden entre elementos iguales, que aquí da igual.

## Conjuntos ordenados

[`cities`](../../crates/domain/src/catalog.rs#L205-L210 "pub fn cities") devuelve un `BTreeSet<&str>`: sin duplicados, ordenado y sin copiar ningún texto (cada `&str` apunta al `String` del catálogo). Un `HashSet` serviría para quitar duplicados, pero itera en un orden **no determinista**, distinto en cada ejecución. Si el orden importa (una respuesta JSON, un test), usa `BTreeMap`/`BTreeSet`.

## Paginar sin `panic`

[`page`](../../crates/domain/src/catalog.rs#L284-L302 "pub fn page<T>") es genérica sobre `T` y devuelve un *slice* del original:

```rust
pub fn page<T>(items: &[T], number: usize, size: usize) -> &[T] {
    let start = number.saturating_mul(size).min(items.len());
    let end = start.saturating_add(size).min(items.len());
    &items[start..end]
}
```

`items[a..b]` hace `panic` si el rango se sale. Aquí nunca ocurre: `saturating_mul` no desborda con números absurdos (`page(&all, usize::MAX, usize::MAX)` devuelve un *slice* vacío) y `min` recorta al final. Cuando no puedas garantizarlo, usa `items.get(a..b)`, que devuelve `Option`. Ese es el estilo de [`find`](../../crates/domain/src/catalog.rs#L277-L281 "fn find"), que usa `get` aunque el índice debería ser válido siempre.

## serde: JSON con forma controlada

`serde` separa **qué** se serializa (tus tipos, con `#[derive(Serialize, Deserialize)]`) de **en qué formato** (`serde_json`, YAML, MessagePack...). El derive genera el código en compilación: sin reflexión, a diferencia de Jackson.

Los atributos `#[serde(...)]` deciden la forma del JSON. Cada uno resuelve un problema concreto del catálogo:

| Atributo | Dónde | Efecto |
|----------|-------|--------|
| `rename_all = "snake_case"` | [`ShowKind`](../../crates/domain/src/show.rs#L12-L23 "pub enum ShowKind") | `Concert` ↔ `"concert"` |
| `transparent` | [`Money`](../../crates/domain/src/money.rs#L10-L24 "pub struct Money") y [los ids](../../crates/domain/src/ids.rs#L18-L23 "pub struct $name") | El newtype desaparece: `4500` y `"5b0f…"` en vez de `{"cents": 4500}` |
| `from`/`into` | [`Seat`](../../crates/domain/src/show.rs#L68-L80 "pub struct Seat") | Un asiento es `[fila, número]`: un tercio del tamaño |
| `tag` + `content` | [`Capacity`](../../crates/domain/src/show.rs#L94-L116 "pub enum Capacity") | `{"type": "zones", "layout": [...]}` |
| `default` | [`Show`](../../crates/domain/src/show.rs#L154-L175 "pub struct Show") | Un campo que falta toma su valor por defecto |
| `skip_serializing_if` | `Show::description` | No escribe `"description": null` |

### Cuatro formas de serializar un enum

serde admite cuatro representaciones para un enum con datos. Así quedaría `Capacity::General { capacity: 500 }` en cada una:

| Representación | Atributo | JSON |
|----------------|----------|------|
| Externa (por defecto) | ninguno | `{"general": {"capacity": 500}}` |
| Interna | `tag = "type"` | `{"type": "general", "capacity": 500}` |
| Adyacente | `tag = "type", content = "layout"` | `{"type": "general", "layout": {"capacity": 500}}` |
| Sin etiqueta | `untagged` | `{"capacity": 500}` |

El plan proponía la interna. No sirve aquí: `Zones(Vec<Zone>)` contiene una **lista**, y una lista no tiene campos junto a los que poner `"type"`. La adyacente funciona con cualquier variante y sigue siendo legible. El test [`json_shapes`](../../crates/domain/src/show.rs#L238-L254 "fn json_shapes") fija la forma exacta de cada una.

### Evolucionar el formato sin romper datos

`description` y `sessions` llevan `#[serde(default)]`: un JSON antiguo sin esos campos se sigue leyendo. El test [`show_round_trip_and_optional_fields`](../../crates/domain/src/show.rs#L256-L274 "fn show_round_trip_and_optional_fields") lo comprueba con un documento «viejo». Al revés, un campo desconocido se ignora por defecto; `#[serde(deny_unknown_fields)]` lo convertiría en error, útil para configuraciones pero peligroso entre servicios que se despliegan por separado.

Un valor inválido, en cambio, es siempre un error con mensaje útil ([`unknown_kind_is_rejected`](../../crates/domain/src/show.rs#L292-L296 "fn unknown_kind_is_rejected")):

```text
unknown variant `opera`, expected one of `concert`, `sports`, `cinema`
```

### Cargar el catálogo

[`from_json`](../../crates/domain/src/catalog.rs#L126-L134 "pub fn from_json") es una línea de serde y otra de validación. [`CatalogError`](../../crates/domain/src/catalog.rs#L58-L67 "pub enum CatalogError") envuelve el error de `serde_json` con `#[from]` (capítulo 04) y añade el caso de ids duplicados, que serde no puede detectar.

```compare
--- java
ObjectMapper mapper = new ObjectMapper()
    .registerModule(new JavaTimeModule())
    .configure(DeserializationFeature.FAIL_ON_UNKNOWN_PROPERTIES, false);
List<Show> shows = mapper.readValue(json,
    new TypeReference<List<Show>>() {});
--- rust
// Fechas con la feature "serde" de chrono; campos desconocidos ignorados por defecto.
let shows: Vec<Show> = serde_json::from_str(json)?;
```

El catálogo de ejemplo, [`data/seed.json`](../../data/seed.json), tiene 12 espectáculos (cuatro de cada tipo) en Madrid, Barcelona y Sevilla, con sesiones de aforo general, por zonas y con butacas numeradas. El test [`seed_has_four_shows_of_each_kind_in_three_cities`](../../crates/domain/src/catalog.rs#L325-L337 "fn seed_has_four_shows_of_each_kind_in_three_cities") lo carga con `include_str!` en cada `cargo test`, así que un error en el fichero rompe la CI.

## Pruébalo tú

```bash
git switch feature/m06-collections-serde
cargo test -p taquilla-domain catalog
cargo run -p taquilla-domain --example search_catalog -- kind=concert city=madrid
cargo run -p taquilla-domain --example search_catalog -- text=noche page=0 size=1
cargo run -p taquilla-domain --example search_catalog -- kind=opera
```

El ejemplo [`search_catalog`](../../crates/domain/examples/search_catalog.rs) reutiliza serde para convertir `kind=concert` en `ShowKind::Concert`.

Experimentos:

1. Quita `move` de uno de los `filter` de `search` y lee el error.
2. Cambia `BTreeSet` por `HashSet` en `cities` y ejecuta el test varias veces.
3. Cambia `Capacity` a `#[serde(tag = "type")]` y observa qué test falla y con qué mensaje.
4. Añade un campo `min_age: Option<u8>` a `Show` sin tocar `seed.json`. ¿Qué atributo necesitas?

## Comprueba lo que sabes

```quiz
? ¿Cuándo se recorre el catálogo en `let it = catalog.search(&f);`?
- [ ] Al llamar a `search`
- [x] Cuando se consume `it`, por ejemplo con `collect` o `count`
- [ ] En cada llamada a `filter`
> Los iteradores son perezosos: los adaptadores solo describen el trabajo.

? Un closure incrementa un contador capturado. ¿Qué trait implementa como mínimo?
- [ ] `Fn`
- [x] `FnMut`
- [ ] `FnOnce` solamente
> Modificar una captura exige `&mut`, así que es `FnMut` (y por tanto también `FnOnce`), pero no `Fn`.

? ¿Por qué `Capacity` usa representación adyacente y no interna?
- [ ] Porque la interna es más lenta
- [x] Porque la variante `Zones(Vec<Zone>)` es una lista y la etiqueta interna necesita un objeto
- [ ] Porque serde no admite la interna con `rename_all`
> Con `tag = "type"` serde intenta poner `"type"` junto a los campos del contenido, y una lista no tiene campos.

? ¿Qué colección usarías para devolver las ciudades sin duplicados y siempre en el mismo orden?
- [ ] `HashSet<&str>`
- [x] `BTreeSet<&str>`
- [ ] `Vec<String>`
> `HashSet` itera en orden no determinista; `BTreeSet` mantiene el orden y la unicidad.

? ¿Qué hace `#[serde(transparent)]` en `Money`?
- [x] Serializa el `Money` como su único campo, un entero de céntimos
- [ ] Oculta el campo en el JSON
- [ ] Permite leer importes con decimales
> El newtype desaparece del formato: `4500`, no `{"cents": 4500}`.
```

## Autoevaluación

- [ ] Sé qué diferencia hay entre `iter()`, `iter_mut()` e `into_iter()`.
- [ ] Sé por qué los iteradores no hacen nada hasta que se consumen.
- [ ] Diferencio `Fn`, `FnMut` y `FnOnce` y sé cuándo hace falta `move`.
- [ ] Puedo añadir un campo opcional al JSON sin romper datos antiguos.
- [ ] Sé por qué un `HashMap` itera en orden no determinista y qué usar si necesito orden.

## Trampas habituales

- `.collect()` sin tipo: anota `Vec<_>` o usa el *turbofish* `collect::<Vec<_>>()`.
- `.clone()` dentro de cada `map` para esquivar préstamos: casi siempre basta con iterar referencias.
- Indexar con `[]` y provocar `panic` con rangos inválidos: usa `get(..)` o acota el rango.
- `to_lowercase()` dentro de un `filter`: una asignación por elemento. Normaliza una vez fuera.
- Cadenas de iteradores ilegibles: a partir de cuatro o cinco pasos, extrae una función.

## Para profundizar

- *The Rust Programming Language*, capítulos 8 (colecciones) y 13 (closures e iteradores).
- *Effective Rust*, ítem 9: preferir transformaciones de iterador a bucles explícitos.
- [serde.rs](https://serde.rs): *Enum representations*, *Field attributes* y *Container attributes*.
- Rustlings: `vecs`, `hashmaps`, `iterators`.

---

Anterior: [05 · Traits y genéricos](05-traits-genericos.md) · [Índice](README.md) · Siguiente: [07 · Módulos, tests y documentación](07-modulos-tests.md)
