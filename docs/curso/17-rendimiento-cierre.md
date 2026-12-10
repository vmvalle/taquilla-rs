# 17 · Rendimiento y cierre

<!-- course: phase="E · Producción" hours="8-10" summary="Medir en lugar de suponer: benchmarks con criterion, una optimización con SIMD medida antes y después, perfiles de compilación, un flamegraph sin perf, una prueba de carga que comprueba aceptadas = aforo y una comparación honesta con Spring Boot. Cierre con retrospectiva." -->

**Rama:** `feature/m17-performance` · **OpenSpec:** [`m17-performance`](../../openspec/changes/archive/2026-12-10-m17-performance/proposal.md) · **Plan original:** [módulo 17](../plan/17-rendimiento-cierre.md) · **Resultados:** [informe de rendimiento](../informe-rendimiento.md) · [retrospectiva](../retrospectiva.md)

## Qué vas a aprender

- Escribir *benchmarks* con `criterion` y leer sus intervalos, y por qué hace falta `black_box`.
- Comparar dos versiones sin que el ruido de la máquina decida por ti.
- Optimizar una búsqueda de subcadenas con `memchr::memmem::Finder`, y qué tiene que ver una vida (`'h`) con eso.
- Medir el efecto de `lto`, `codegen-units`, `panic` y `strip`, y crear un perfil de compilación propio para perfilar.
- Obtener un *flamegraph* sin `perf` y leerlo.
- Diseñar una prueba de carga que compruebe **corrección** («aceptadas = aforo»), no solo velocidad.
- Comparar con Java sin hacer trampas, y saber qué parte de la diferencia es del lenguaje y qué parte de la base de datos.

## Puente desde Java

| Java | Rust |
|------|------|
| JMH (`@Benchmark`, `Blackhole`) | `criterion` (`bench_function`, `std::hint::black_box`) |
| Calentamiento del JIT (`@Warmup`) | No hay JIT: criterion calienta solo para estabilizar cachés y frecuencia |
| JFR, async-profiler | `perf`, `cargo flamegraph`, `samply`; aquí, `pprof` dentro del proceso |
| Opciones de la JVM (`-XX:...`) | `[profile.release]`: decisiones de **compilación**, no de ejecución |
| `-Xmx`, pausas de GC | Memoria determinista, sin recolector |
| HikariCP (`aliveBypassWindowMs`) | `PgPoolOptions::test_before_acquire` |

## Cómo se trabaja el rendimiento

Rust tiene fama de rápido, y eso invita a optimizar por intuición. El capítulo defiende lo contrario: **no se optimiza nada que no se haya medido**, y después de cambiarlo se vuelve a medir. El ciclo es siempre el mismo:

```mermaid
flowchart LR
    goal["1 · Objetivo<br/>¿qué tiene que mejorar<br/>y cuánto?"] --> measure["2 · Medir<br/>benchmark o prueba de carga"]
    measure --> profile["3 · Perfilar<br/>¿dónde se va el tiempo?"]
    profile --> change["4 · Un cambio<br/>solo uno"]
    change --> again["5 · Medir otra vez<br/>en las mismas condiciones"]
    again -->|"mejoró de verdad"| keep(["se queda"])
    again -->|"no se distingue del ruido"| revert(["se deshace"])
    keep -.-> measure
```

Hay tres tipos de medida, y cada una responde a una pregunta. Confundirlas es el error más habitual:

| Tipo | Qué mide | Herramienta aquí | Responde a | En Java |
|------|----------|------------------|------------|---------|
| *Micro-benchmark* | Una función aislada, millones de veces | `criterion` | ¿Es esta versión de la función más rápida que la otra? | JMH |
| Perfil (*profile*) | En qué funciones gasta CPU un programa en marcha | `pprof` + `inferno` | ¿Dónde se va el tiempo? | async-profiler, JFR |
| Prueba de carga | El servicio entero, con peticiones reales por la red | `oha` y un script propio | ¿Cuántas peticiones aguanta y con qué latencia? | Gatling, JMeter, k6 |

### Vocabulario del capítulo

| Término | Qué es |
|---------|--------|
| Latencia | Cuánto tarda **una** petición |
| Rendimiento (*throughput*) | Cuántas peticiones se atienden por segundo |
| Percentil (p50, p95, p99) | El valor por debajo del cual queda ese porcentaje de las peticiones. El p99 son las más lentas, las que más nota el usuario |
| Ruido | Variación entre dos medidas idénticas: otros procesos, la frecuencia de la CPU, las cachés |
| Intervalo de confianza | El rango donde está el valor real con alta probabilidad. Si los de dos versiones se solapan, no hay diferencia demostrada |
| SIMD | Instrucciones del procesador que operan sobre varios datos a la vez: comparar 16 o 32 bytes de un golpe |
| Inserción en línea (*inlining*) | Sustituir la llamada a una función por su cuerpo, para ahorrar la llamada y permitir más optimizaciones |
| LTO (*link-time optimization*) | Optimizar el programa entero al enlazarlo, cruzando los límites entre crates |
| Perfilador por muestreo | Interrumpe el programa cientos de veces por segundo y anota qué función se estaba ejecutando |
| *Flamegraph* | Dibujo de esas muestras: cada caja es una función y su anchura, la parte del tiempo que ocupa |

> [!NOTE]
> **Lo que cambia viniendo de Java.** En la JVM, el rendimiento se decide en ejecución: el JIT necesita calentar, el GC introduce pausas y las opciones `-XX` cambian el resultado sin recompilar. En Rust se decide **al compilar**. No hay calentamiento ni pausas, y las palancas son el perfil de compilación y el propio código. Por eso un *benchmark* de Rust es más estable, y por eso medir siempre con `--release`: el perfil `dev` puede ser diez veces más lento o más.

## Micro-benchmarks con criterion

Los *benchmarks* de [`crates/domain/benches/domain.rs`](../../crates/domain/benches/domain.rs) miden lo que se ejecuta a menudo y no hace I/O: el *parser* de consultas, la búsqueda en el catálogo y el cálculo de precios. En [`Cargo.toml`](../../crates/domain/Cargo.toml) se declaran con `harness = false`, porque criterion trae su propio `main` (las macros `criterion_group!` y `criterion_main!`) en lugar del arnés de tests de `cargo`.

```bash
cargo bench -p taquilla-domain --bench domain                          # todo
cargo bench -p taquilla-domain --bench domain -- search                # filtra por nombre
cargo bench -p taquilla-domain --bench domain -- --save-baseline antes
cargo bench -p taquilla-domain --bench domain -- --baseline antes      # compara
```

Tres piezas que hay que entender:

- **`std::hint::black_box`** impide que el optimizador vea a través de un valor. Sin ella, `Query::parse("texto fijo")` podría calcularse en tiempo de compilación y el *benchmark* mediría nada. Es el `Blackhole` de JMH, pero en la entrada además de en la salida.
- **`Throughput::Elements`** convierte el tiempo en «elementos por segundo», que es lo que se compara entre tamaños: la [búsqueda](../../crates/domain/benches/domain.rs#L80-L116 "fn search(c") se mide con 1.000 y con 10.000 espectáculos para ver que escala de forma lineal.
- **Un intervalo, no un número.** `time: [84.4 µs 85.1 µs 85.8 µs]` es el intervalo de confianza de la mediana. Si dos intervalos se solapan, no hay diferencia demostrada.

### La optimización, medida

[`Catalog::search`](../../crates/domain/src/catalog.rs#L163-L190 "pub fn search") buscaba el texto con `key.title.contains(t)`. `str::contains` es correcto y rápido, pero **prepara un buscador de subcadenas en cada llamada**, y se llamaba una vez por espectáculo. Ahora:

```rust
let text = text.map(|t| Finder::new(t.as_bytes()).into_owned());
// ...
.filter(move |(_, key)| text.as_ref().is_none_or(|finder| finder.find(key.title.as_bytes()).is_some()))
```

`memchr::memmem::Finder` se prepara una vez por búsqueda y recorre los títulos con instrucciones SIMD. Su tipo es `Finder<'n>`: toma prestada la aguja (`t`), que es una variable local de `search`. Como el iterador que devuelve `search` vive más que esa variable, el compilador no dejaría guardarlo dentro. `into_owned()` copia la aguja y devuelve un `Finder<'static>`, que ya no depende de nada prestado. Es la misma idea que `Cow::into_owned` del capítulo 08.

El primer intento de medir la mejora engañó: con `--save-baseline` antes del cambio y `--baseline` después, **todas** las búsquedas mejoraron entre un 20 y un 30 %, también las que no buscan texto. Era la máquina: vCPU compartidas cuya velocidad cambia entre una ejecución y otra. La solución es el grupo [`substring`](../../crates/domain/benches/domain.rs#L118-L146 "fn substring"), que ejecuta las dos variantes **en el mismo proceso**, una tras otra, así que el ruido les afecta por igual: `contains` 135-147 µs, `Finder` 78-85 µs en tres ejecuciones. Casi el doble de rápido.

## Perfiles de compilación

El perfil `release` del [workspace](../../Cargo.toml) ya era agresivo desde el capítulo 01. Ahora sabemos cuánto vale, medido con `catalog` compilado desde cero:

| Perfil | Compilación | Binario | Peticiones/s |
|--------|-------------|---------|--------------|
| `release` por defecto | 134 s | 25,9 MB | 1.358 |
| LTO `thin`, `codegen-units = 1`, `panic = "abort"`, `strip` | 129 s | 9,4 MB | 1.480 |
| LTO `fat` (el nuestro) | 166 s | 8,2 MB | 1.500 |

- **LTO** (*link-time optimization*) optimiza el programa entero al enlazar, por encima de los límites de cada crate: puede insertar en línea una función de `serde_json` en nuestro código. `fat` lo hace con todo a la vez; `thin`, en paralelo y casi igual de bien.
- **`codegen-units = 1`** compila cada crate como una sola unidad: más lento, pero el optimizador ve más.
- **`panic = "abort"`** no genera el código para deshacer la pila. El binario es más pequeño, pero un pánico mata el proceso: ya no se puede capturar con `catch_unwind`. En un servicio con un orquestador que lo reinicia es aceptable.
- **`strip`** quita los símbolos. Por eso hace falta otro perfil para perfilar.

El perfil [`profiling`](../../Cargo.toml) hereda de `release` (`inherits = "release"`) y solo cambia dos cosas: conserva los símbolos y añade las tablas de líneas (`debug = "line-tables-only"`). Así el perfilador puede poner nombre a cada función sin cambiar el código que se mide.

## Un *flamegraph* sin `perf`

`cargo flamegraph` usa `perf`, que necesita permisos del núcleo que un contenedor no suele tener. [`examples/profile.rs`](../../services/catalog/examples/profile.rs) muestrea desde dentro del proceso con `pprof`: un temporizador envía una señal 999 veces por segundo (no 1.000, para no ir al compás de trabajos periódicos) y el manejador guarda la pila de cada hilo. Al terminar escribe las pilas en formato *folded* (una línea por pila distinta, con su número de muestras), y la herramienta `inferno-flamegraph` las dibuja.

```bash
cargo install inferno
DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/bench \
  cargo run --profile profiling -p taquilla-catalog --example profile &
oha -z 25s -c 64 'http://127.0.0.1:3200/shows?city=madrid'
inferno-flamegraph < catalog.folded > flamegraph.svg
```

La dependencia `pprof` tenía una función `flamegraph` integrada, pero arrastraba una versión antigua de `quick-xml` con dos vulnerabilidades. `cargo deny` (capítulo 16) bloqueó el cambio, y por eso el dibujo lo hace una herramienta de línea de comandos, que no entra en el grafo de dependencias.

Un *flamegraph* en miniatura. Las pilas crecen hacia arriba: cada función está apoyada en la que la llamó.

```text
            ┌───────────────┐┌──────┐
            │ decode<Capac.>││ otro │        ← lo más alto es donde se gasta la CPU
       ┌────┴───────────────┴┴──────┴──┐┌─────────┐
       │ with_sessions                 ││ to_json │
┌──────┴───────────────────────────────┴┴─────────┴───┐
│ list_shows (handler)                                │   ← más abajo, quien llama
└─────────────────────────────────────────────────────┘
  anchura = porcentaje de muestras, NO orden en el tiempo
```

**Cómo se lee.** El eje horizontal no es el tiempo: es la proporción de muestras. Cada caja es una función; encima, las que llama. Lo que importa es la **anchura**. En [el *flamegraph* del listado](../rendimiento/flamegraph-catalog.svg), la caja propia más ancha es `decode<Capacity>`: el 19 % de las muestras decodifica el JSON de la columna `layout` de cada sesión... que el listado no usa, porque `ShowDto` solo necesita cuántas sesiones hay y la primera fecha.

### Lo que encontramos leyendo el código de una dependencia

El *flamegraph* también mostraba tiempo en devolver conexiones al *pool*. Leyendo el código de `sqlx-core` resultó que SQLx hace un `ping` a PostgreSQL **cada vez que una conexión vuelve al *pool*** y, por defecto (`test_before_acquire(true)`), **otro cada vez que sale**. Con tres consultas por petición, seis idas y vueltas de más. HikariCP solo valida las conexiones que llevan más de 500 ms sin usarse.

Una línea, en [`connect_postgres`](../../crates/service/src/lib.rs#L40-L58 "pub async fn connect_postgres") y en los otros dos sitios donde se abre un *pool*: `.test_before_acquire(false)`. Resultado: de 1.448 a 1.697 peticiones por segundo (+17 %) y el p99 de 58 a 50 ms. La mayor mejora del módulo, y no es código nuestro.

### Dos arreglos después de medir

Una revisión posterior del código volvió a medir, en una máquina de 4 vCPU con la base `bench`, y cambió dos cosas. Las dos cifras de cada fila son de la misma máquina y la misma sesión.

| Qué | Antes | Después |
|-----|-------|---------|
| Listado (`/shows?city=madrid`, 64 conexiones): peticiones/s | 2.360 | 4.240 |
| Listado: p99 | 38 ms | 22 ms |
| Listado: CPU del servicio por petición | 0,36 ms | 0,18 ms |
| Saga: 200 reservas hasta tener 200 cobros | 47 s | 6,5 s |
| Apertura de venta (3.000 reservas aceptadas): peticiones/s | 830-850 | 700-850 (sin cambio) |

- **El listado ya no lee lo que no usa.** [`search`](../../services/catalog/src/repository/postgres.rs#L85-L147 "async fn search") devuelve un [`ShowSummary`](../../services/catalog/src/repository.rs#L21-L45 "pub struct ShowSummary") calculado por la base (`count(*)` y `min(starts_at)` por espectáculo) en lugar de espectáculos completos: una consulta menos, ningún JSON de aforo que decodificar y ningún texto copiado al construir la respuesta, porque el resumen se **mueve** dentro del DTO ([`From<ShowSummary>`](../../services/catalog/src/dto.rs#L54-L69 "impl From<ShowSummary> for ShowDto")). Era la caja ancha del *flamegraph*.
- **`payments` cobraba de uno en uno.** Cada cobro espera a la pasarela entre 50 y 400 ms, y el consumidor no tomaba el siguiente mensaje hasta terminar: unos 4 cobros por segundo, hiciera lo que hiciera la CPU. Ningún *flamegraph* lo enseña, porque esperar no gasta CPU; se ve midiendo el tiempo de punta a punta. Ahora atiende ocho a la vez ([`Handler::concurrency`](../../crates/events/src/consumer.rs#L31-L41 "fn concurrency(&self) -> usize"), capítulos 14 y 15).

Un tercer cambio **no se nota** en ninguna medida de punta a punta, y conviene decirlo: el *outbox* serializa el evento directamente a los bytes que van a PostgreSQL ([`enqueue`](../../crates/events/src/outbox.rs#L22-L55 "pub async fn enqueue")) en lugar de construir antes un `serde_json::Value`. Ahorra alrededor de medio microsegundo por evento al escribir y uno al publicar, frente a milisegundos de base de datos. Se queda porque el código es igual de corto, no porque acelere nada.

## Prueba de carga: aceptadas = aforo

La velocidad no sirve de nada si se venden más entradas que plazas. [`bench/load/opening.sh`](../../bench/load/opening.sh) arranca `booking` y `gateway` contra una base de prueba, y [`opening.py`](../../bench/load/opening.py) lanza compradores concurrentes contra la misma sesión, cada uno con su clave de idempotencia (por eso no sirve `oha`, que repite las mismas cabeceras). Al final compara la respuesta HTTP con lo que dice la base:

```text
$ bench/load/opening.sh 1000 1 100
requests: 1000 in 1.2 s (807/s)
status codes: {201: 100, 409: 900}
accepted: 100 bookings x 1 = 100 places
database: sold=100 capacity=100 bookings=100
```

Exactamente el aforo con las tres estrategias del capítulo 12, también con 3.000 compradores de dos entradas sobre 1.000 plazas. El [informe](../informe-rendimiento.md#4-prueba-de-carga-del-flujo-de-reserva) tiene la tabla completa.

## Rust frente a Java

[`bench/java-catalog`](../../bench/java-catalog/src/main/java/dev/taquilla/catalog/CatalogApplication.java) implementa las dos rutas de lectura del catálogo en Spring Boot 4.2 (Java 21, hilos virtuales, `JdbcTemplate`, HikariCP), con las mismas consultas, el mismo JSON y el mismo *pool*. El resumen del [informe](../informe-rendimiento.md#5-comparación-con-java):

| | Rust | Java |
|---|---|---|
| Arranque | 40 ms | 3 s |
| Memoria bajo carga | 16 MB | 400 MB |
| Listado: peticiones/s | 1.697 | 1.928 |
| Listado: p99 | 50 ms | 129 ms |
| CPU del servicio por petición (listado) | 0,49 ms | 0,65 ms |
| Imagen | 56 MB | ~480 MB |

La tabla es anterior a la consulta de resumen del listado. Con ella el listado en Rust sirve un 80 % más en la misma máquina, pero la versión Java no se ha vuelto a medir con la consulta equivalente, así que esas dos filas ya no comparan lo mismo.

La lectura honesta: en peticiones por segundo del listado **gana Java**, porque el límite lo pone PostgreSQL (1,5 núcleos en todas las pruebas) y Java ocupa menos tiempo cada conexión. Rust gana en todo lo que depende del proceso: memoria, arranque, imagen, CPU por petición y, sobre todo, la cola de latencias, sin JIT ni recolector. Antes de decir «Rust es X veces más rápido», mira quién está usando la CPU.

## Así evolucionó

- `Catalog::search` usa `memmem::Finder` en lugar de `str::contains`.
- Los tres *pools* de PostgreSQL (`catalog`, `booking` y `taquilla-service`) desactivan `test_before_acquire`.
- Después, tras otra ronda de medidas: el listado devuelve resúmenes calculados por la base, `payments` cobra varias reservas a la vez y el *outbox* serializa sin `serde_json::Value`.
- El workspace gana el perfil `profiling` y las dependencias de desarrollo `criterion` y `pprof`.

## Pruébalo tú

> [!TIP]
> Las guías de [pruebas de carga](../guia/04-pruebas-de-carga.md) y de [monitorización y rendimiento](../guia/05-monitorizacion.md) explican cómo repetir cada medida de este capítulo y cómo leer su salida, incluida una apertura de venta con la saga completa.

```bash
git switch feature/m17-performance
cargo bench -p taquilla-domain --bench domain
open target/criterion/report/index.html
```

Experimentos:

1. Quita el `black_box` de `query/parse`. ¿Qué tiempo da? ¿Te lo crees?
2. Cambia `Finder` por `contains` y compara con `--baseline`. Repite tres veces. ¿Cuánto varía una búsqueda que no cambiaste?
3. Arranca todo con `docker compose up -d --build`, haz 200 reservas con `opening.py` y cuenta cuánto tarda `select count(*) from charges` en llegar a 200. Repite con `PAYMENTS_CONCURRENCY=1`. ¿Qué pasa si lo subes a 20 con un *pool* de 10 conexiones?
4. Vuelve a poner `test_before_acquire(true)` y lanza `opening.sh`. ¿Cambia el p99?
5. Lanza la versión Java sin calentamiento (`oha` justo al arrancar). ¿Cuánto tarda en alcanzar su ritmo?

## Comprueba lo que sabes

```quiz
? ¿Para qué sirve `black_box` en un benchmark?
- [ ] Para medir con más precisión el reloj
- [x] Para que el optimizador no calcule el resultado en compilación ni elimine el trabajo
- [ ] Para aislar el benchmark en otro hilo
> Sin ella, una entrada constante puede convertir la función entera en una constante.

? Tras un cambio, todas las búsquedas mejoran un 25 %, también las que no tocaste. ¿Qué concluyes?
- [ ] Que el cambio mejoró también esas rutas
- [x] Que es ruido de la máquina; hay que comparar en el mismo proceso o repetir
- [ ] Que criterion está mal configurado
> Si mejora lo que no cambió, la diferencia viene de fuera del código.

? ¿Por qué `Finder::new(...).into_owned()`?
- [ ] Para que sea más rápido
- [x] Para que no tome prestada la aguja, que es local, y pueda vivir dentro del iterador devuelto
- [ ] Porque `Finder` no implementa `Clone`
> `into_owned` copia la aguja y da un `Finder<'static>`.

? El servicio usa 0,8 núcleos y PostgreSQL 1,5. ¿Qué optimizarías primero?
- [ ] El perfil de compilación
- [ ] La serialización JSON
- [x] Las consultas y las idas y vueltas a la base
> El cuello de botella está en la base; acelerar el servicio no sube el rendimiento.

? ¿Qué pierde un binario compilado con `panic = "abort"`?
- [ ] Los mensajes de pánico
- [x] La posibilidad de capturar un pánico con `catch_unwind`
- [ ] Las optimizaciones de LTO
> No se genera el código para deshacer la pila: el pánico termina el proceso.
```

## Autoevaluación

- [ ] Sé distinguir latencia, rendimiento y cola, y por qué el p99 importa más que la media.
- [ ] Puedo explicar un *flamegraph* a otra persona.
- [ ] Sé qué parte de la mejora viene del lenguaje y qué parte de decisiones de arquitectura.
- [ ] Puedo decir en qué tipo de servicio elegiría Rust y en cuál seguiría con Java, con argumentos.
- [ ] He leído código ajeno de calidad (por ejemplo, `sqlx-core` o `mini-redis`) y he aprendido algo aplicable a Taquilla.

## Trampas habituales

- Comparar un binario `debug` con una JVM caliente.
- Medir en una máquina con otras cargas, sin repetir, y fiarse de una sola ejecución.
- Optimizar sin perfil previo.
- Concluir «Rust es X veces más rápido» sin mirar la CPU de la base de datos.
- Una prueba de carga que mide velocidad pero no comprueba el resultado.

## Qué viene después

| Camino | Recursos |
|--------|----------|
| Dominar el lenguaje | *Rust for Rustaceans*, *Programming Rust* 3.ª ed., *Effective Rust* completo |
| Concurrencia a fondo | *Rust Atomics and Locks* |
| Integrar Rust con tu código Java | JNI o la API de funciones externas de Java (Panama) para un módulo crítico; compáralo con un servicio aparte |
| Backend de producción | *Zero To Production In Rust* de principio a fin |
| WebAssembly | Rust en navegadores y en entornos *edge* |
| Contribuir | Elige una dependencia de Taquilla (Axum, SQLx, Tonic...) y arregla una incidencia para principiantes |

Y para Taquilla: fechas con `jiff`, propagar `traceparent` y una prueba de carga nocturna en el CI. Están en la [retrospectiva](../retrospectiva.md#qué-haría-distinto).

## Para profundizar

- [The Rust Performance Book](https://nnethercote.github.io/perf-book/), de Nicholas Nethercote.
- [`criterion`](https://bheisler.github.io/criterion.rs/book/) y [`memchr`](https://docs.rs/memchr).
- [Perfiles de compilación](https://doc.rust-lang.org/cargo/reference/profiles.html) en el libro de Cargo.
- [`pprof-rs`](https://github.com/tikv/pprof-rs) e [`inferno`](https://github.com/jonhoo/inferno); [Brendan Gregg sobre *flamegraphs*](https://www.brendangregg.com/flamegraphs.html).
- *Effective Rust*, ítem 20: no optimices prematuramente.

---

Anterior: [16 · Observabilidad y producción](16-observabilidad-produccion.md) · [Índice](README.md) · Siguiente: —
