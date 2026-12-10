# 12 · Concurrencia y consistencia: reservas sin sobreventa

<!-- course: phase="C · Datos y consistencia" hours="10-12" summary="Qué garantiza Rust (sin data races) y qué no (carreras lógicas): atómicos, Send y Sync, y el servicio de reservas con tres estrategias en PostgreSQL, idempotencia y expiración con SKIP LOCKED." -->

**Rama:** `feature/m12-concurrency` · **OpenSpec:** [`m12-concurrency`](../../openspec/changes/archive/2026-12-10-m12-concurrency/proposal.md) · **Plan original:** [módulo 12](../plan/12-concurrencia-reservas.md)

## Qué vas a aprender

- Distinguir una *data race*, que Rust impide al compilar, de una **condición de carrera lógica**, que no impide.
- Usar atómicos: `AtomicU32::try_update` y cómo elegir el `Ordering`.
- Reservar plazas sin sobreventa con tres estrategias: actualización condicional, bloqueo pesimista y bloqueo optimista.
- Hacer idempotente una operación con una clave única y `on conflict`.
- Liberar reservas caducadas con `for update skip locked`.
- Probar la concurrencia de verdad: 1.000 compradores a la vez contra PostgreSQL.

## Puente desde Java

| Java | Rust |
|------|------|
| Un `HashMap` compartido sin sincronizar compila y falla en ejecución | Compartir sin sincronizar **no compila** (`Send` y `Sync`) |
| `synchronized`, `ReentrantLock` | `Mutex<T>`, `RwLock<T>`: el dato vive dentro del cerrojo |
| `AtomicInteger.updateAndGet` / `compareAndSet` | `AtomicU32::try_update` / `compare_exchange` |
| `volatile` y el *Java Memory Model* | `Ordering` explícito en cada operación atómica |
| `@Lock(PESSIMISTIC_WRITE)` | `select ... for update`, escrito en SQL |
| `@Version` | Columna `version` y `where version = $n` |
| Cabecera `Idempotency-Key` + tabla con `unique` | Lo mismo: `unique` + `on conflict do nothing` |

El compilador de Rust impide que dos hilos escriban a la vez en la misma memoria. **No** impide el patrón «leo que quedan 5, decido, escribo»: dos peticiones pueden leer lo mismo antes de que ninguna escriba. Ese problema es idéntico en Java y se resuelve igual, con diseño de datos y transacciones.

## El problema: dos compradores y una plaza

Queda **una** entrada y dos personas pulsan «comprar» en el mismo instante. Cada petición la atiende una tarea distinta, quizá en una réplica distinta del servicio. Si el código lee cuántas quedan, decide y después escribe, puede pasar esto:

```mermaid
sequenceDiagram
    participant A as Compradora A
    participant DB as Base de datos (sold = 99, capacity = 100)
    participant B as Comprador B
    A->>DB: ¿cuántas quedan?
    DB-->>A: 1
    B->>DB: ¿cuántas quedan?
    DB-->>B: 1
    Note over A,B: las dos peticiones deciden que hay sitio
    A->>DB: sold = 100
    B->>DB: sold = 100
    Note over DB: dos entradas vendidas,<br/>una plaza: sobreventa
```

A este fallo se le llama **actualización perdida** (*lost update*) o patrón *check-then-act*: entre comprobar y actuar, el mundo cambió. Todo el capítulo son formas de conseguir que comprobar y actuar sean **un solo paso indivisible**.

El capítulo trabaja en dos niveles, y conviene no mezclarlos:

| Nivel | Qué se comparte | Quién protege | Herramientas |
|-------|-----------------|---------------|--------------|
| Memoria de un proceso | Variables entre hilos o tareas | El compilador de Rust (`Send`, `Sync`) y los tipos que eliges | `Mutex`, `RwLock`, atómicos |
| Datos entre procesos | Filas de la base de datos entre réplicas del servicio | PostgreSQL: transacciones y bloqueos de fila | `update ... where`, `for update`, columna `version` |

### Vocabulario del capítulo

| Término | Qué es |
|---------|--------|
| *Data race* | Dos hilos acceden a la misma memoria a la vez, sin sincronizar, y al menos uno escribe. En Rust seguro no compila |
| Condición de carrera | El resultado depende del orden en que se entrelazan dos operaciones. Ningún compilador la detecta |
| Operación atómica | Una operación que el resto del sistema ve entera o no ve: nunca a medias |
| *Compare-and-swap* (CAS) | «Escribe el valor nuevo solo si el actual sigue siendo el que leí». Es la instrucción del procesador sobre la que se construyen los atómicos |
| Bloqueo pesimista | Bloquear antes de leer: los demás esperan |
| Bloqueo optimista | No bloquear: al escribir se comprueba que nadie cambió el dato, y si cambió, se reintenta |
| Idempotencia | Repetir la misma operación tiene el mismo efecto que hacerla una vez |
| Contención | Muchos compitiendo por el mismo recurso (la misma fila, el mismo cerrojo) |
| Réplica | Otra copia del mismo servicio en ejecución, para repartir carga |

## *Data race* frente a carrera lógica

Una *data race* es un acceso simultáneo a la misma memoria, sin sincronizar, con al menos una escritura. En Rust no compila. Para compartir un valor entre hilos, su tipo debe ser `Sync`, y para moverlo a otro hilo, `Send`. Un `Cell<u32>` no es `Sync`; un `AtomicU32` sí.

> [!IMPORTANT]
> **`Send` y `Sync` son *traits* marcadores que el compilador deduce solo.** Un tipo es `Send` si se puede **mover** a otro hilo, y `Sync` si se puede **compartir** por referencia (`&T`) entre hilos. Nadie los implementa a mano: un `struct` es `Sync` si todos sus campos lo son. `Rc` no es `Send` (su contador no es atómico), `RefCell` no es `Sync` y el guardia de un `std::sync::Mutex` no es `Send`. Por eso `thread::spawn` o `tokio::spawn` con un tipo que no cumple **no compila**. En Java nada de esto está en los tipos: un `HashMap` compartido compila y falla en producción.

Los tipos que has visto hasta ahora, clasificados:

| Tipo | `Send` (se puede mover a otro hilo) | `Sync` (se puede compartir entre hilos) | Por qué |
|------|:--:|:--:|---------|
| `u32`, `String`, `Vec<T>` | sí | sí | No tienen estado compartido oculto |
| `Rc<T>` | no | no | Su contador de dueños no es atómico |
| `Arc<T>` | sí | sí | Su contador es atómico |
| `Cell<T>`, `RefCell<T>` | sí | no | Permiten modificar a través de `&T` sin sincronizar |
| `Mutex<T>`, `RwLock<T>` | sí | sí | Solo dejan pasar a uno (o a varios lectores) cada vez |
| `AtomicU32` | sí | sí | Cada operación es indivisible |
| `MutexGuard<T>` de `std` | no | sí | Debe soltar el cerrojo el mismo hilo que lo tomó |

Pero «no hay *data races*» no significa «no hay errores de concurrencia». El test [`check_then_act_oversells_without_a_data_race`](../../services/booking/src/quota.rs#L94-L116 "fn check_then_act_oversells_without_a_data_race") lo demuestra. Todos los accesos son atómicos y el código compila sin avisos, y aun así se venden dos entradas para una plaza:

```rust
let left = remaining.load(Ordering::Relaxed);   // comprobar
both_read.wait();                                // los dos hilos han leído 1
if left >= 1 {
    remaining.store(left - 1, Ordering::Relaxed); // actuar
    sold.fetch_add(1, Ordering::Relaxed);
}
```

La `Barrier` fuerza el entrelazado desafortunado en cada ejecución, así que el test no depende de la suerte. El error no está en la memoria, sino en la lógica: comprobar y actuar son dos pasos separados.

## Atómicos: comprobar y actuar en un paso

[`Quota::take`](../../services/booking/src/quota.rs#L25-L52 "pub fn take") hace las dos cosas en una sola operación indivisible:

```rust
pub fn take(&self, n: u32) -> bool {
    self.remaining
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |left| left.checked_sub(n))
        .is_ok()
}
```

`try_update` lee el valor, calcula el nuevo con el cierre y lo guarda con un *compare-and-swap*. Si otro hilo lo cambió entre medias, repite con el valor nuevo. Si el cierre devuelve `None` (con `checked_sub`, cuando no quedan plazas suficientes), se detiene. Fíjate en que `take` recibe `&self` y no `&mut self`: el atómico permite modificar a través de una referencia compartida, como un `Cell` pero seguro entre hilos. [`a_thousand_takers_never_oversell`](../../services/booking/src/quota.rs#L74-L92 "fn a_thousand_takers_never_oversell") lo comprueba con ocho hilos.

> [!NOTE]
> El plan original usa `fetch_update`. Rust 1.95 estabilizó la misma operación con el nombre `try_update`, y las versiones actuales marcan `fetch_update` como obsoleto. Por eso el *workspace* exige ahora `rust-version = "1.95"`: Clippy avisa (`incompatible_msrv`) si usas algo más nuevo que la versión mínima declarada.

**¿Qué `Ordering`?** Aquí `Relaxed`, y razonado, no por costumbre. Cada operación sobre **un** atómico es indivisible sea cual sea el `Ordering`. El orden solo importa cuando el atómico sirve para publicar **otros** datos. Si al tomar plaza escribiéramos también el nombre del comprador en otra variable, la escritura del contador necesitaría `Release` y la lectura del otro hilo `Acquire`, para que el nombre fuera visible antes que el contador. Este contador no publica nada más. En Java, `AtomicInteger` usa siempre el orden más fuerte, sin dejarte elegir.

¿Por qué el servicio no usa `Quota`? Porque vive en la memoria de **un** proceso, y Taquilla tendrá varias réplicas. El único sitio que ven todas a la vez es la base de datos.

## El servicio de reservas

[`services/booking`](../../services/booking/src/lib.rs) es el nuevo servicio. Todavía no tiene API (llega en el capítulo 13); su núcleo es [`BookingStore::reserve`](../../services/booking/src/store.rs#L211-L303 "pub async fn reserve"), que en **una transacción**:

1. comprueba la cantidad (de 1 a 8, capítulo 04);
2. toma las plazas con la estrategia configurada;
3. calcula el precio con la política del capítulo 05, usando la ocupación **anterior** a esta reserva;
4. inserta la reserva `pending`, que caduca a los 10 minutos;
5. confirma.

```mermaid
sequenceDiagram
    participant C as Cliente
    participant B as BookingStore
    participant P as PostgreSQL
    C->>B: reserve(sesión, 2, clave)
    B->>P: begin
    B->>P: update inventory ... where sold + 2 <= capacity
    P-->>B: capacity, sold_before, price, kind
    B->>B: calculate_total (política del cap. 05)
    B->>P: insert into bookings ... on conflict (idempotency_key) do nothing
    B->>P: commit
    B-->>C: Reservation { id, total, expires_at }
```

Si cualquier paso falla, el `?` sale de la función, `tx` se suelta sin `commit` y la base deshace todo (capítulo 11): nunca quedan plazas tomadas sin reserva.

Los fallos de la base se convierten en [`BookingError::Storage`](../../crates/domain/src/error.rs#L19-L69 "pub enum BookingError") con la función [`storage`](../../services/booking/src/store.rs#L778-L787 "pub(crate) fn storage"). Esta anota el detalle en el log y devuelve un mensaje genérico, así que el cliente no ve nombres de tablas. La variante guarda un `String` y no un `sqlx::Error` para que el dominio siga sin depender de la base de datos.

## Tres estrategias

[`Strategy`](../../services/booking/src/strategy.rs#L6-L22 "pub enum Strategy") elige cómo se toman las plazas. Se configura con `BOOKING_STRATEGY`, de modo que las tres se pueden medir con la misma carga.

### A · Actualización condicional

[`take_atomic`](../../services/booking/src/store.rs#L627-L660 "async fn take_atomic") comprueba y descuenta en **una sentencia**:

```sql
update inventory
   set sold = sold + $2
 where session_id = $1 and sold + $2 <= capacity
returning capacity, sold - $2 as "sold_before!", price_cents, kind
```

`inventory` es la tabla de booking con una fila por sesión: aforo, plazas vendidas, precio base y tipo de espectáculo (para la política de precio). Al final del capítulo se explica de dónde salen sus filas.

¿Por qué no hay sobreventa sin un bloqueo explícito? PostgreSQL bloquea la fila mientras la actualiza. Una segunda transacción que quiere actualizar la misma fila **espera**. Cuando la primera confirma, la segunda **vuelve a evaluar el `where` contra la fila ya confirmada** (en el nivel de aislamiento por defecto, *read committed*, en el que cada sentencia ve lo que otras transacciones ya han confirmado). Si `sold` ya no deja sitio, la fila no cumple la condición y el `update` no afecta a ninguna. Es el mismo «comprobar y actuar en un paso» que `try_update`, hecho por la base.

Si no se actualiza ninguna fila, [`why_not`](../../services/booking/src/store.rs#L756-L769 "async fn why_not") distingue con una consulta si la sesión no existe o si no hay plazas, y cuántas quedan.

### B · Bloqueo pesimista

[`take_pessimistic`](../../services/booking/src/store.rs#L662-L702 "async fn take_pessimistic") bloquea la fila al leerla:

```sql
select capacity, sold, price_cents, kind
  from inventory
 where session_id = $1
   for update
```

Las demás reservas de la sesión esperan en cola hasta el `commit`. Rust puede leer, decidir y escribir con calma, pero el bloqueo dura dos viajes a la base en lugar de uno. `for update` bloquea solo la fila de esa sesión: las demás sesiones se siguen vendiendo en paralelo.

### C · Bloqueo optimista

[`take_optimistic`](../../services/booking/src/store.rs#L704-L754 "async fn take_optimistic") lee sin bloquear y escribe solo si nadie cambió la fila mientras tanto:

```sql
update inventory set sold = sold + $2, version = version + 1
 where session_id = $1 and version = $3
```

Si otra transacción ganó, la versión ya no coincide, no se actualiza ninguna fila y se vuelve a leer, como mucho `max_retries` veces más. Es el `@Version` de JPA, pero con el bucle de reintentos a la vista. Si se agotan, la reserva falla con `Storage("session too busy...")`: **reintentar sin límite** es una de las trampas del módulo.

Las tres, lado a lado:

| | A · Condicional | B · Pesimista | C · Optimista |
|-|-----------------|---------------|---------------|
| Idea | Comprobar y descontar en un `update` | Bloquear la fila, leer, decidir, escribir | Leer la versión, escribir solo si no cambió |
| SQL clave | `update ... where sold + $n <= capacity` | `select ... for update` | `update ... where version = $v` |
| Viajes a la base | 1 | 2 | 2 o más, si hay reintentos |
| Los demás compradores | Esperan lo que dura un `update` | Esperan toda la transacción | No esperan; el que pierde reintenta |
| Va bien cuando | La regla cabe en un `where` | La decisión necesita lógica en Rust con el dato bloqueado | Los conflictos son raros |
| Va mal cuando | La regla es demasiado compleja para SQL | Hay mucha contención y transacciones largas | Hay mucha contención: los reintentos se acumulan |
| En JPA | Una consulta `@Modifying` | `@Lock(PESSIMISTIC_WRITE)` | `@Version` |

### Medidas

El ejemplo [`strategies`](../../services/booking/examples/strategies.rs#L45-L73 "async fn main") lanza 4.000 compras con las tres estrategias, con y sin contención. Los resultados y cuándo elegir cada estrategia están en el anexo [Estrategias de reserva medidas](estrategias-reserva.md). En resumen: con una sola sesión muy disputada gana la A, la C acumula reintentos, y repartidas entre muchas sesiones las tres rinden igual. Taquilla usa la A por defecto.

## Idempotencia

Un móvil sin cobertura reenvía la compra, o el usuario pulsa dos veces. Cada [`BookingRequest`](../../services/booking/src/store.rs#L25-L37 "pub struct BookingRequest") lleva una `idempotency_key` que el cliente genera una vez por compra y repite en cada reintento. La columna tiene un índice `unique` (capítulo 11), y `reserve` la usa dos veces:

- **Camino rápido:** si la clave ya existe, devuelve esa reserva con `replayed: true`, sin abrir una transacción.
- **Dos reintentos a la vez:** los dos pasan el camino rápido. El `insert ... on conflict (idempotency_key) do nothing` del segundo **espera** a que el primero confirme y entonces no inserta nada. El segundo suelta su transacción, lo que devuelve sus plazas, y responde con la reserva del primero.

```mermaid
sequenceDiagram
    participant C as Cliente
    participant B as booking
    participant P as PostgreSQL
    C->>B: reservar (clave K)
    B->>P: insert bookings (clave K)
    P-->>B: insertada
    B--xC: la respuesta se pierde por el camino
    Note over C: el cliente no sabe si se reservó: reintenta
    C->>B: reservar (clave K)
    B->>P: ¿existe una reserva con la clave K?
    P-->>B: sí
    B-->>C: la misma reserva, replayed = true
    Note over P: una sola reserva y las plazas<br/>descontadas una sola vez
```

[`concurrent_retries_book_once`](../../services/booking/tests/concurrency.rs#L139-L161 "async fn concurrent_retries_book_once") lanza 20 reintentos simultáneos de la misma compra: todos reciben el mismo id y solo se descuentan 3 plazas.

## Expiración con `SKIP LOCKED`

Una reserva sin pagar a tiempo debe devolver sus plazas. [`release_expired`](../../services/booking/src/expiration.rs#L29-L111 "pub async fn release_expired") lo hace en **una sentencia** con CTE que modifican datos. Una CTE (*common table expression*) es una subconsulta con nombre, declarada con `with nombre as (...)`, que el resto de la sentencia usa como si fuera una tabla. En PostgreSQL puede contener un `update` o un `delete` y devolver las filas afectadas con `returning`:

```sql
with expired as (
    update bookings b set status = 'expired'
     where b.id in (select id from bookings
                     where status = 'pending' and expires_at <= $1
                     order by expires_at limit $2
                       for update skip locked)
 returning b.session_id, b.quantity
), released as (
    select session_id, sum(quantity)::int4 as places from expired group by session_id
), restored as (
    update inventory i set sold = i.sold - r.places
      from released r where i.session_id = r.session_id
 returning r.places
)
select (select count(*) from expired) as "bookings!",
       (select coalesce(sum(places), 0) from restored) as "places!"
```

- **`for update skip locked`** toma solo las filas que nadie tiene bloqueadas. Si hay dos réplicas del servicio, cada una procesa un lote distinto en lugar de esperar a la otra. Una reserva que se está pagando en ese momento queda para la siguiente pasada. Volverás a usarlo en el capítulo 14 para la tabla *outbox*.
- **`limit $2`** procesa por lotes: una pasada nunca bloquea millones de filas.
- Las CTE con `update` se ejecutan siempre, aunque nadie las lea, y todo ocurre en una transacción.

[`expiration_loop`](../../services/booking/src/expiration.rs#L113-L149 "pub async fn expiration_loop") la ejecuta cada 5 segundos con el mismo esquema que el trabajo de pagos del capítulo 09: `interval`, `select!` y un `CancellationToken` para pararlo. El [`main`](../../services/booking/src/main.rs#L60-L174 "async fn main()") del servicio, de momento, solo arranca ese bucle.

> [!NOTE]
> **Así evolucionó.** En el [capítulo 13](13-grpc-tonic.md) el servicio sirve gRPC, `main` arranca también el servidor, y `expiration_loop` recibe un `AvailabilityFeed` donde anuncia las plazas devueltas. `release_expired` devuelve además la disponibilidad de cada sesión afectada. En el [capítulo 14](14-eventos-bus-outbox.md) abre una transacción explícita, la CTE devuelve los identificadores de las reservas caducadas en lugar de contarlas, y por cada una escribe un evento `BookingExpired` en el outbox.

## Probar la concurrencia de verdad

[`tests/concurrency.rs`](../../services/booking/tests/concurrency.rs#L1-L7 "//! Bookings against a real PostgreSQL") usa `#[sqlx::test]` como el capítulo 11. El corazón es [`stampede`](../../services/booking/tests/concurrency.rs#L53-L83 "async fn stampede"): 1.000 tareas compran a la vez 100 plazas y el test comprueba que las plazas de las reservas confirmadas coinciden con el contador de la sesión y que nunca pasan de 100.

```rust
for buyer in 0..1_000 {
    let store = store.clone();
    let request = BookingRequest { session, quantity: quantity(buyer), idempotency_key: format!("{session}-buyer-{buyer}") };
    buyers.spawn(async move { store.reserve(&request, now()).await });
}
```

Dos detalles importan:

- **El *pool* de [`wide`](../../services/booking/tests/concurrency.rs#L32-L41 "async fn wide") tiene 20 conexiones.** Con una sola, todas las transacciones irían en fila y cualquier estrategia, incluso una incorrecta, pasaría el test. Es una de las trampas del plan.
- **Cada estrategia tiene su test**, con 1 plaza por comprador (se venden exactamente 100) y [con cantidades de 1 a 4](../../services/booking/tests/concurrency.rs#L104-L117 "async fn no_strategy_oversells_with_mixed_quantities"), donde pueden quedar hasta 3 plazas que ninguna petición restante cabe en ellas, pero nunca una de más.

Además: [idempotencia](../../services/booking/tests/concurrency.rs#L119-L137 "async fn the_same_key_books_once"), [errores de sesión inexistente y aforo insuficiente](../../services/booking/tests/concurrency.rs#L163-L195 "async fn explains_why_a_booking_failed"), [precio dinámico según la ocupación](../../services/booking/tests/concurrency.rs#L197-L215 "async fn concerts_get_dearer_as_they_fill_up") y [expiración que devuelve plazas](../../services/booking/tests/concurrency.rs#L217-L259 "async fn expired_bookings_give_their_places_back").

## Así evolucionó el modelo

- `Session` gana un **precio base** ([`price`](../../crates/domain/src/show.rs#L177-L192 "pub struct Session")), necesario para cobrar. La API del catálogo lo pide al crear sesiones y lo devuelve en `/shows/{id}/sessions`. En las sesiones por zonas es el precio más barato, el «desde» del cartel; elegir zona o butaca queda como ejercicio.
- La columna llega con una migración nueva, [`0003_session_price.sql`](../../migrations/0003_session_price.sql#L5-L6 "alter table sessions"). No se edita la `0001`, porque las bases que ya la aplicaron no volverían a ejecutarla.
- `BookingError` gana la variante `Storage`.

> **Así evolucionó.** Hasta la versión 1.2.0 las plazas vendidas eran la columna `sold` de `sessions`, una tabla del catálogo, y las consultas unían `sessions` con `shows` para saber el tipo de espectáculo. Funcionaba, pero dos servicios escribían en la misma tabla. Ahora booking tiene su propia tabla `inventory` ([`0006_booking_inventory.sql`](../../migrations/0006_booking_inventory.sql#L8-L20 "create table inventory")), y las filas llegan con el evento `ShowPublished` del catálogo ([`inventory::stock`](../../services/booking/src/inventory.rs#L15-L59 "pub async fn stock"), capítulo 14). Los bloques de este capítulo ya muestran la versión con `inventory`; las tres estrategias no cambiaron.

## Pruébalo tú

```bash
git switch feature/m12-concurrency
cargo test -p taquilla-booking                       # atómicos, sin base de datos
docker compose up -d postgres
export DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla
cargo test -p taquilla-booking --test concurrency -- --ignored
cargo run --release -p taquilla-booking --example strategies
```

Experimentos:

1. Escribe una estrategia D, «leer y luego escribir» sin `for update` ni versión, y pásale `stampede`. ¿Vende de más? Prueba a escribir `sold = $calculado` y luego `sold = sold + $2`: ¿en cuál de las dos salta el *constraint* y en cuál se pierden ventas sin que nadie se entere?
2. Cambia `wide` para que el *pool* tenga 1 conexión y pasa el test de la estrategia D. ¿Por qué ahora «funciona»?
3. Pon `max_retries: 0` en la estrategia C y repite el test de 1.000 compradores. ¿Cuántas compras fallan con `Storage`?
4. Quita `skip locked` y ejecuta dos `release_expired` a la vez desde dos tareas. ¿Qué cambia en el tiempo que tardan?
5. Añade una tabla `reserved_seats` con `unique (session_id, row, number)` y traduce la violación de unicidad (`is_unique_violation`) a un error `SeatTaken`.

## Comprueba lo que sabes

```quiz
? Dos hilos leen un `AtomicU32` con valor 1, y cada uno guarda `valor - 1` si era al menos 1. ¿Qué tipo de error es?
- [ ] Una *data race*: Rust no lo compila
- [x] Una carrera lógica: compila, no hay *data race* y aun así se vende dos veces
- [ ] Ninguno: los atómicos lo impiden
> Cada acceso es atómico, pero comprobar y actuar son dos pasos. `try_update` o `compare_exchange` los unen en uno.

? ¿Por qué la estrategia A no necesita `for update`?
- [ ] Porque usa el nivel de aislamiento *serializable*
- [x] Porque el `update` bloquea la fila, y una transacción que esperaba vuelve a evaluar el `where` contra la fila ya confirmada
- [ ] Porque PostgreSQL ejecuta los `update` de uno en uno en toda la base
> Comprobar y escribir ocurren en la misma sentencia, sobre la versión confirmada de la fila.

? ¿Qué hace `for update skip locked`?
- [ ] Bloquea la tabla entera
- [x] Bloquea las filas seleccionadas y se salta las que otra transacción ya tiene bloqueadas
- [ ] Lee sin bloquear nada
> Varios trabajadores se reparten las filas sin esperarse. Es la base de las colas sobre PostgreSQL.

? Un contador atómico de plazas no publica ningún otro dato. ¿Qué `Ordering` necesita?
- [x] `Relaxed`: la atomicidad no depende del orden
- [ ] `SeqCst`, siempre
- [ ] `Acquire` al leer y `Release` al escribir
> El orden solo importa cuando el atómico sirve para hacer visibles otras escrituras.

? Un test de concurrencia pasa con un *pool* de 1 conexión. ¿Qué demuestra?
- [ ] Que la estrategia es correcta
- [x] Poco: con una conexión las transacciones van en fila y nunca compiten
- [ ] Que el *pool* es demasiado grande
> Para que el test signifique algo, las transacciones tienen que solaparse.
```

## Autoevaluación

- [ ] Explico la diferencia entre una *data race* y una carrera lógica.
- [ ] Sé por qué la estrategia A no necesita bloquear explícitamente y qué garantiza PostgreSQL en ese `update`.
- [ ] Sé qué hace `SKIP LOCKED` y cuándo es útil.
- [ ] Sé cuándo basta un `AtomicU32` y cuándo hace falta un `Mutex` o la base de datos.
- [ ] Puedo justificar el `Ordering` que he elegido.

## Trampas habituales

- Leer la disponibilidad, decidir en Rust y escribir después: la receta de la sobreventa.
- Un *pool* más pequeño que la concurrencia del test: la prueba pasa porque todo va en fila.
- Reintentar sin límite en el bloqueo optimista.
- Usar `Ordering::Relaxed`, o `SeqCst`, por costumbre y sin razonarlo.
- Contar plazas en la memoria de un proceso cuando hay varias réplicas.
- Confiar en la idempotencia sin un índice `unique`: dos reintentos simultáneos pasan la comprobación a la vez.

## Para profundizar

- *The Rust Programming Language*, capítulo 16: concurrencia, `Send` y `Sync`.
- [*Rust Atomics and Locks*](https://marabos.nl/atomics/), capítulos 1 a 3, gratis en línea.
- *Effective Rust*, ítem 17: cuidado con el paralelismo con estado compartido.
- PostgreSQL: [bloqueos explícitos](https://www.postgresql.org/docs/current/explicit-locking.html) y [niveles de aislamiento](https://www.postgresql.org/docs/current/transaction-iso.html).
- Tutorial de Tokio, sección [*Shared state*](https://tokio.rs/tokio/tutorial/shared-state).

---

Anterior: [11 · Persistencia con SQLx](11-persistencia-sqlx.md) · [Índice](README.md) · Siguiente: [13 · gRPC con Tonic](13-grpc-tonic.md)
