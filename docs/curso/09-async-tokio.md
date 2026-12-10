# 09 · Async con Tokio

<!-- course: phase="B · Async y web" hours="10-12" summary="Futures perezosos, el runtime Tokio, tareas, canales acotados, semáforos, select!, cancelación, apagado ordenado y tiempo virtual en tests: el servicio de pagos." -->

**Rama:** `feature/m09-async-tokio` · **OpenSpec:** [`m09-async-tokio`](../../openspec/changes/archive/2026-12-10-m09-async-tokio/proposal.md) · **Plan original:** [módulo 09](../plan/09-async-tokio.md)

## Qué vas a aprender

- Qué es un `Future` en Rust y por qué no hace nada hasta que alguien lo espera.
- Lanzar tareas con Tokio y recoger su resultado con `JoinSet`.
- Limitar la concurrencia con un semáforo y desacoplar con canales acotados.
- Esperar a lo primero que ocurra con `select!`, y qué significa que una rama sea *cancel safe*.
- Apagar un servicio sin perder trabajo a medias.
- Probar código con tiempos de espera sin esperar de verdad.
- Por qué una llamada bloqueante dentro de una tarea es un error grave.

Empieza la fase B. El primer servicio de verdad es `payments`: cobra reservas a través de una pasarela lenta, con un máximo de cobros simultáneos, y caduca en segundo plano las reservas que nadie pagó.

## Puente desde Java

| Java | Rust / Tokio |
|------|--------------|
| `CompletableFuture` | `Future`, compuesto con `async` y `.await` |
| El futuro empieza a ejecutarse al crearlo | Un future **no hace nada** hasta que se le hace `.await` o se lanza |
| Hilos virtuales | Tareas de Tokio (`tokio::spawn`) sobre unos pocos hilos |
| `ExecutorService` | El runtime (`#[tokio::main]`) |
| `BlockingQueue` acotada | `tokio::sync::mpsc::channel(n)` |
| `Semaphore` | `tokio::sync::Semaphore` |
| `ScheduledExecutorService` | `tokio::time::interval` |
| `Future.cancel(true)` | Soltar (`drop`) el future: se cancela en su siguiente `.await` |
| `ExecutorService.shutdown()` + `awaitTermination` | `CancellationToken` + esperar las tareas |
| Pool para tareas bloqueantes | `tokio::task::spawn_blocking` |

## Por qué async, y qué es Tokio

Un servicio pasa casi todo su tiempo **esperando**: a la base de datos, a otro servicio, a la pasarela de pago. La pregunta es qué hace el hilo mientras espera.

| Modelo | Mientras espera | 10.000 esperas a la vez | En Java |
|--------|-----------------|-------------------------|---------|
| Un hilo por petición | El hilo queda bloqueado, ocupando su pila (del orden de 1 MB) | 10.000 hilos del sistema operativo | Tomcat clásico, `ExecutorService` |
| Asíncrono | La tarea se aparta y el hilo atiende a otra | Unos pocos hilos y 10.000 tareas de pocos cientos de bytes | Hilos virtuales (Java 21), WebFlux |

Rust resuelve el segundo modelo con tres piezas. Las dos primeras están en el lenguaje; la tercera es una biblioteca:

| Pieza | Qué es | Quién la aporta |
|-------|--------|-----------------|
| `Future` | Un valor que representa un cálculo que **todavía no ha terminado** | La biblioteca estándar |
| `async` / `.await` | Sintaxis para escribir futures como si fuera código secuencial | El lenguaje |
| *Runtime* | El programa que ejecuta los futures: reparte tareas entre hilos y las despierta cuando llega lo que esperaban | Una biblioteca: **Tokio** |

**Tokio** es el runtime asíncrono más usado de Rust, y sobre él están construidas las bibliotecas del resto del curso: Axum (HTTP), SQLx (base de datos), Tonic (gRPC) y el cliente de NATS. Además del planificador trae temporizadores, red asíncrona, canales y semáforos. El atributo `#[tokio::main]` sobre `async fn main()` arranca el runtime y ejecuta `main` dentro de él.

```mermaid
flowchart LR
    spawn(["tokio::spawn(future)"]) --> queue["Cola de tareas<br/>listas para avanzar"]
    queue -->|"un hilo libre<br/>coge una"| workers["Hilos de trabajo<br/>uno por núcleo"]
    workers -->|"llega a un .await que<br/>aún no puede terminar"| waiting["Tareas esperando<br/>la base de datos, 200 ms,<br/>un mensaje..."]
    waiting -->|"el reactor avisa:<br/>ya llegó lo que esperaba"| queue
    workers -->|"la tarea termina"| done(["resultado en<br/>su JoinHandle"])
```

El **reactor** es la parte del runtime que habla con el sistema operativo: le pide que avise cuando llegue un dato por la red o venza un temporizador, y entonces devuelve la tarea a la cola.

Una **tarea** es un future que se le entrega al runtime con `tokio::spawn`. Es el equivalente de un hilo virtual: muy barata, y miles de ellas comparten unos pocos hilos reales. Cada `.await` es un punto donde la tarea puede apartarse para dejar el hilo a otra. Entre dos `.await`, nadie la interrumpe.

```mermaid
sequenceDiagram
    participant R as Runtime (hilo de trabajo)
    participant F as Future de charge()
    participant G as Pasarela de pago
    R->>F: poll: «avanza lo que puedas»
    F->>G: envía la petición
    F-->>R: Pending: «estoy esperando, avísame»
    Note over R: el hilo atiende otras tareas
    G-->>F: llega la respuesta (el reactor despierta la tarea)
    R->>F: poll otra vez
    F-->>R: Ready(resultado)
```

### Vocabulario del capítulo

| Término | Qué es | En Java |
|---------|--------|---------|
| *Future* | Un cálculo pendiente; no avanza si nadie lo sondea | `CompletableFuture`, pero perezoso |
| `.await` | «Espera este future y dame su resultado»; solo se puede escribir dentro de código `async` | `future.get()`, sin bloquear el hilo |
| Sondear (*poll*) | Pedirle a un future que avance; lo hace el runtime, casi nunca tú | — |
| Tarea (*task*) | Un future entregado al runtime con `tokio::spawn`; se ejecuta por su cuenta | Un hilo virtual |
| `JoinHandle` | Lo que devuelve `spawn`: sirve para esperar el resultado de la tarea | El `Future` que devuelve `submit()` |
| Canal (*channel*) | Una cola para pasar mensajes entre tareas; `mpsc` significa varios productores y un consumidor | `BlockingQueue` |
| Contrapresión (*backpressure*) | Que el productor tenga que esperar cuando el consumidor no da abasto | Una cola acotada que bloquea en `put` |
| Semáforo | Un número fijo de permisos; quien no consigue uno, espera | `Semaphore` |
| Cancelar | Dejar de sondear un future y soltarlo | `Future.cancel` |
| Concurrencia / paralelismo | Avanzar varias cosas alternándolas / ejecutarlas a la vez en varios núcleos. Tokio da las dos | — |

> [!NOTE]
> **¿Hilos o tareas?** Los hilos del capítulo 08 (`std::thread`) siguen sirviendo para trabajo que usa CPU sin parar. Las tareas son para trabajo que **espera**. Un servicio web es casi todo espera, y por eso el resto del curso es asíncrono.

## Futures perezosos

Una `async fn` no ejecuta nada al llamarla: devuelve un **future**, una máquina de estados que el compilador genera a partir del cuerpo de la función. Avanza solo cuando alguien la *sondea* (`poll`), y quien sondea es el runtime cuando haces `.await` o `tokio::spawn`.

```rust,run
async fn charge() -> u32 {
    println!("  cobrando...");
    45
}

#[tokio::main]
async fn main() {
    let future = charge(); // nada impreso todavía
    println!("future creado");
    let amount = future.await; // ahora sí se ejecuta
    println!("cobrados {amount} €");
}
```

En Java, `CompletableFuture.supplyAsync(...)` empieza a trabajar al instante. En Rust, un future que nadie espera no se ejecuta nunca, y el compilador avisa (`unused_must_use`) si lo olvidas.

> [!IMPORTANT]
> **Async sin runtime incluido.** Rust define `Future` y `async`/`.await` en el lenguaje, pero no trae un planificador. Lo aporta una biblioteca: Tokio, la más usada. Cada `.await` es un punto donde la tarea puede ceder el hilo a otra. Entre dos `.await` el código se ejecuta sin interrupciones, y el compilador comprueba que lo que cruza un `.await` puede cambiar de hilo (`Send`).

## La pasarela de pago

[`PaymentGateway`](../../services/payments/src/gateway.rs#L30-L43 "pub trait PaymentGateway") es un *trait* con un método asíncrono:

```rust
pub trait PaymentGateway: Send + Sync + 'static {
    fn charge(&self, booking: BookingId, amount: Money)
        -> impl Future<Output = Result<Payment, PaymentError>> + Send;
}
```

Las implementaciones pueden escribir `async fn charge(...)` sin más. La firma del trait usa `impl Future + Send` en lugar de `async fn` para **prometer** que el future se puede mover entre hilos, algo que `tokio::spawn` exige. Un trait con métodos asíncronos no se puede usar como `dyn PaymentGateway`; por eso la cola es genérica (`G: PaymentGateway`). Si alguna vez necesitas `dyn`, existe el crate `async-trait`.

[`SimulatedGateway`](../../services/payments/src/gateway.rs#L45-L74 "pub struct SimulatedGateway .. impl PaymentGateway for SimulatedGateway") es determinista: la latencia (50 ms + `id % 350` ms) y el rechazo (ids múltiplos de 10) dependen solo del identificador de la reserva, así que los tests son reproducibles. Espera con `tokio::time::sleep`, que suspende la tarea y libera el hilo.

[`charge_with_timeout`](../../services/payments/src/gateway.rs#L76-L91 "pub async fn charge_with_timeout") añade un plazo con `tokio::time::timeout`. Si vence, el future del cobro se **suelta**, y eso lo cancela. Fíjate en el `?` final: `timeout` devuelve `Result<Result<Payment, PaymentError>, Elapsed>`; `map_err` convierte el error externo y `?` lo desenvuelve.

> [!WARNING]
> **Un *timeout* no significa que el cobro no ocurrió.** La pasarela pudo cobrar y tardar en responder. Por eso `PaymentError::Timeout` es distinto de `Rejected`: antes de reintentar hay que consultar. La idempotencia llega en el capítulo 12.

## Tests con tiempo virtual

Probar un *timeout* de 2 s esperando 2 s de verdad hace los tests lentos y frágiles. Con la *feature* `test-util` de Tokio:

```rust
#[tokio::test(start_paused = true)]
async fn timeout_without_waiting_for_real() { ... }
```

El reloj de Tokio arranca **parado** y salta hacia delante cuando todas las tareas están esperando un temporizador. El test [`timeout_without_waiting_for_real`](../../services/payments/src/gateway.rs#L135-L151 "async fn timeout_without_waiting_for_real") simula 400 ms de pasarela y comprueba que en tiempo real tarda menos de 100 ms. [`the_deadline_is_exact`](../../services/payments/src/gateway.rs#L153-L171 "async fn the_deadline_is_exact") va más allá: avanza el reloj a mano con `tokio::time::advance` y comprueba que a los 150 ms el cobro no ha terminado y a los 151 sí.

Toda la suite del servicio (más de 1 000 cobros simulados) se ejecuta en milisegundos.

## La cola de cobros

[`process_charges`](../../services/payments/src/queue.rs#L81-L141 "pub async fn process_charges") recibe peticiones por un canal y las cobra en paralelo, con un límite:

```rust
let permit = Arc::clone(&permits).acquire_owned().await?;   // espera una plaza libre
let request = requests.recv().await?;                        // espera una petición
tasks.spawn(async move {
    let outcome = charge_with_timeout(&*gateway, ...).await;
    drop(permit);                                            // libera la plaza
    outcome
});
```

```mermaid
flowchart LR
    producers["Quien pide cobros"] -->|"send().await<br/>espera si la cola está llena"| channel[["Canal mpsc acotado"]]
    sem{{"Semáforo<br/>50 permisos"}} -->|"1 · acquire_owned().await<br/>espera un permiso libre"| loop["Bucle de<br/>process_charges"]
    channel -->|"2 · recv().await<br/>saca una petición"| loop
    loop -->|"3 · spawn: una tarea por cobro,<br/>con su permiso"| tasks["Tareas en vuelo (JoinSet)<br/>como mucho 50"]
    tasks -->|"charge().await"| gateway["Pasarela de pago"]
    tasks -. "al terminar sueltan el permiso" .-> sem
```

El bucle pide primero el permiso y después la petición: así nunca saca del canal un cobro que todavía no puede atender.

Las piezas:

- **`mpsc::channel(n)` acotado.** Si la cola se retrasa, `send` espera en lugar de acumular peticiones en memoria. Un canal sin límite (`unbounded_channel`) se llena en silencio hasta agotar la memoria.
- **`Semaphore` con 50 permisos.** Cada cobro en vuelo tiene uno; el siguiente espera a que alguien lo libere. El permiso es *owned* (`acquire_owned`) para poder moverlo a la tarea. Se libera al soltarlo, como un guardia de cerrojo.
- **`JoinSet`** guarda los `JoinHandle` de las tareas. `try_join_next` recoge las terminadas sin esperar, para que el conjunto no crezca sin fin; `join_next().await` espera la siguiente. Si una tarea hace `panic`, llega como `JoinError` y se cuenta en el [resumen](../../services/payments/src/queue.rs#L41-L54 "pub struct Summary"), en lugar de perderse.

El test [`a_thousand_charges_never_more_than_fifty_in_flight`](../../services/payments/tests/queue.rs#L39-L66 "async fn a_thousand_charges_never_more_than_fifty_in_flight") lanza 1 000 cobros con una pasarela de prueba ([`CountingGateway`](../../services/payments/tests/queue.rs#L14-L30 "struct CountingGateway .. impl PaymentGateway for CountingGateway")) que cuenta con atómicos cuántos hay en vuelo: el máximo es exactamente 50.

> [!TIP]
> Lanzar una tarea con `tokio::spawn` y descartar su `JoinHandle` es como un `executor.submit()` cuyo `Future` nadie consulta: si falla, nadie se entera. Guarda los *handles* (en un `JoinSet` si son muchos) y revisa sus resultados.

## `select!` y cancelación

`tokio::select!` espera varios futures a la vez y se queda con **el primero que termine**. Los demás se sueltan, es decir, se cancelan. La cola lo usa para atender el apagado mientras espera:

```rust
let request = tokio::select! {
    () = shutdown.cancelled() => break,
    request = requests.recv() => match request {
        Some(request) => request,
        None => break,          // todos los emisores se fueron
    },
};
```

```mermaid
flowchart LR
    select{{"select!"}} --> a["rama 1: shutdown.cancelled()"]
    select --> b["rama 2: requests.recv()"]
    a -->|"termina primero"| win["se ejecuta el código de la rama 1"]
    b -. "se suelta: queda cancelada" .-> drop(["su future deja de existir"])
```

La pregunta clave con `select!` es: **¿qué se pierde si esta rama se cancela a medias?** Una rama es *cancel safe* si soltarla antes de terminar no pierde nada. `mpsc::Receiver::recv` lo es: si no llegó a devolver el mensaje, el mensaje sigue en el canal. `Semaphore::acquire_owned` también: si no llegó a obtener el permiso, no se queda con ninguno. En cambio, un future que lee la mitad de un mensaje de un *socket* y se cancela pierde esa mitad. La documentación de Tokio indica en cada método si es *cancel safe*.

> [!IMPORTANT]
> **Cancelar es soltar.** En Java, cancelar un `Future` interrumpe un hilo que puede ignorar la interrupción. En Rust, un future cancelado simplemente deja de sondearse y se libera: su código no vuelve a ejecutarse desde el último `.await`, y los destructores (`Drop`) de lo que tenía se ejecutan. No hay `InterruptedException` que capturar, pero tampoco hay garantía de que el código tras un `.await` llegue a ejecutarse.

## Expiración en segundo plano

[`expiration_loop`](../../services/payments/src/expiration.rs#L43-L74 "pub async fn expiration_loop") ejecuta [`expire_overdue`](../../services/payments/src/expiration.rs#L21-L41 "pub fn expire_overdue") cada `period` hasta que se cancela el *token*:

```rust
loop {
    tokio::select! {
        _ = ticker.tick() => { /* caducar las vencidas */ }
        () = token.cancelled() => break total,
    }
}
```

Tres decisiones de diseño:

- **Reloj inyectado.** La hora de negocio viene de un [`Clock`](../../crates/domain/src/clock.rs#L12-L16 "pub trait Clock"): [`SystemClock`](../../crates/domain/src/clock.rs#L18-L28 "pub struct SystemClock .. impl Clock for SystemClock") en producción y [`ManualClock`](../../crates/domain/src/clock.rs#L30-L59 "pub struct ManualClock .. impl Clock for ManualClock") en los tests, que solo avanza cuando se le pide. El test [`the_loop_follows_the_injected_clock_and_stops_on_cancel`](../../services/payments/src/expiration.rs#L119-L147 "async fn the_loop_follows_the_injected_clock_and_stops_on_cancel") separa los dos relojes: el de Tokio decide cuándo se ejecuta el bucle; el de negocio, qué reservas han vencido. El crate de dominio ni siquiera tiene acceso al reloj del sistema: su `chrono` no activa la *feature* `clock`.

> [!NOTE]
> **Así evolucionó.** En el capítulo 10 el servicio de catálogo también necesitó un reloj, y `Clock` se movió de `payments` al dominio. `SystemClock` quedó detrás de una *feature* de Cargo, `system-clock`, que activan los servicios y no el dominio. Los enlaces de arriba ya apuntan a su nueva ubicación.
- **`std::sync::Mutex`, no `tokio::sync::Mutex`.** El cerrojo protege una pasada rápida en memoria y **nunca** se mantiene durante un `.await`. En ese caso el `Mutex` estándar es más rápido, y es lo que recomienda la propia documentación de Tokio. El asíncrono es para cuando hay que mantener el cerrojo mientras se espera algo.
- **`MissedTickBehavior::Delay`.** Si una pasada se retrasa, el siguiente tic espera el periodo completo en lugar de disparar una ráfaga para recuperar.

### Un guardia estándar no cruza un `.await`

Si mantienes un `std::sync::MutexGuard` durante un `.await`, el compilador lo detecta:

```rust,compile_fail
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[tokio::main]
async fn main() {
    let sold = Arc::new(Mutex::new(0_u32));
    let counter = Arc::clone(&sold);
    tokio::spawn(async move {
        let mut guard = counter.lock().unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
        *guard += 1;
    });
}
```

```text
error: future cannot be sent between threads safely
  |
  = help: within `{async block}`, the trait `Send` is not implemented for `std::sync::MutexGuard<'_, u32>`
note: future is not `Send` as this value is used across an await
  |
9 |         let mut guard = counter.lock().unwrap();
  |             --------- has type `std::sync::MutexGuard<'_, u32>` which is not `Send`
10|         tokio::time::sleep(Duration::from_millis(10)).await;
  |                                                       ^^^^^ await occurs here, with `mut guard` maybe used later
```

El motivo: la tarea podría reanudarse en otro hilo tras el `.await`, y un cerrojo del sistema operativo debe liberarlo el mismo hilo que lo tomó. Arreglo: soltar el guardia antes de esperar (un bloque `{ ... }` o `drop(guard)`), o usar `tokio::sync::Mutex` si de verdad hay que mantenerlo.

## Apagado ordenado

El binario [`main.rs`](../../services/payments/examples/charge_queue.rs#L30-L92 "async fn main()") arranca la cola y la expiración, alimenta 200 cobros de ejemplo y espera a lo primero: que termine el lote o que llegue Ctrl+C.

> **Así evolucionó.** En el [capítulo 15](15-saga-servicios.md), `payments` pasa a ser un consumidor de la saga de venta y su `main` cobra los eventos `SeatsReserved`. Este programa de práctica se conserva como ejemplo, `examples/charge_queue.rs`, y los comandos de este capítulo ya lo lanzan con `--example charge_queue`.

```rust
let summary = tokio::select! {
    summary = &mut queue => summary,
    () = ctrl_c() => {
        shutdown.cancel();
        queue.await
    }
};
```

Un único [`CancellationToken`](https://docs.rs/tokio-util/latest/tokio_util/sync/struct.CancellationToken.html) (de `tokio-util`) avisa a todas las tareas. Al cancelarlo, la cola deja de aceptar peticiones, cuenta las que quedaron en el canal como `not_started` y **espera a los cobros en vuelo**: nunca se cobra a un cliente sin registrar el resultado. Lo comprueba [`shutdown_waits_for_charges_in_flight`](../../services/payments/tests/queue.rs#L121-L155 "async fn shutdown_waits_for_charges_in_flight").

```bash
cargo run -p taquilla-payments --example charge_queue
```

Salida real pulsando Ctrl+C a los 250 ms:

```text
INFO taquilla_payments: Ctrl+C received: finishing charges in flight
INFO taquilla_payments::expiration: expiration job stopped total=0
INFO taquilla_payments::queue: charge queue stopped summary=Summary { paid: 135, rejected: 14, timed_out: 0, panicked: 0, not_started: 51 }
INFO taquilla_payments: payments service stopped summary=Summary { paid: 135, rejected: 14, timed_out: 0, panicked: 0, not_started: 51 } expired=0
```

135 + 14 + 51 = 200: ninguna petición se perdió.

> [!NOTE]
> El perfil `release` del workspace usa `panic = "abort"` (capítulo 01). Con él, un `panic` en cualquier tarea termina el proceso entero en lugar de llegar como `JoinError`. Para un servicio es una opción razonable: falla rápido y el orquestador lo reinicia. Si prefieres aislar fallos por tarea, usa `panic = "unwind"` en ese binario.

## No bloquees el runtime

Tokio ejecuta muchas tareas sobre pocos hilos. Si una tarea hace algo **bloqueante** (`std::thread::sleep`, leer un fichero grande con `std::fs`, un cálculo de varios segundos, un driver de base de datos síncrono), ocupa su hilo y ninguna otra tarea puede usarlo mientras tanto.

El ejemplo [`blocking_runtime`](../../services/payments/examples/blocking_runtime.rs) lo mide. Una tarea «latido» quiere despertar cada 10 ms; a su lado, otra espera 3 × 100 ms de tres formas distintas. Se mide el peor retraso del latido:

```bash
cargo run --release -p taquilla-payments --example blocking_runtime
```

```text
work waits with  worst heartbeat delay
ThreadSleep                    290 ms
TokioSleep                       1 ms
SpawnBlocking                    1 ms
```

- **`std::thread::sleep`**: el latido se queda congelado casi 300 ms. Mientras tanto, en un servicio real, ninguna otra petición asignada a ese hilo avanza.
- **`tokio::time::sleep`**: la tarea se suspende y el hilo queda libre. Es la versión correcta de una espera.
- **`spawn_blocking`**: si el código bloqueante es inevitable (una biblioteca síncrona, compresión, *hashing* de contraseñas), se manda a un *pool* de hilos aparte y se espera su resultado con `.await`.

## Pruébalo tú

```bash
git switch feature/m09-async-tokio
cargo test -p taquilla-payments
cargo run -p taquilla-payments --example charge_queue   # y pulsa Ctrl+C a mitad
RUST_LOG=debug cargo run -p taquilla-payments --example charge_queue
cargo run --release -p taquilla-payments --example blocking_runtime
```

Experimentos:

1. Cambia `max_in_flight` a 5 y ejecuta el binario. ¿Cuánto tarda el lote?
2. En `process_charges`, quita la rama de `shutdown` del segundo `select!`. ¿Qué test falla y por qué?
3. Cambia el canal del binario a capacidad 1. ¿Cambia el resultado? ¿Y el tiempo?
4. Mantén el `MutexGuard` de `expire_overdue` durante un `tokio::time::sleep` y lee el error.

## Comprueba lo que sabes

```quiz
? ¿Qué hace `let f = charge();` si `charge` es una `async fn`?
- [ ] Ejecuta la función en otro hilo
- [x] Crea un future que no se ejecuta hasta que alguien haga `f.await` o lo lance
- [ ] Ejecuta la función hasta el primer `.await`
> Los futures de Rust son perezosos. En Java, `CompletableFuture.supplyAsync` empieza al instante.

? ¿Por qué la cola usa un semáforo en vez de lanzar una tarea por petición sin límite?
- [ ] Porque Tokio no admite más de 50 tareas
- [x] Para no saturar la pasarela con más cobros simultáneos de los que soporta
- [ ] Porque los semáforos son más rápidos que las tareas
> Las tareas son baratas, pero el recurso externo no. El límite protege a la pasarela y al propio servicio.

? En un `select!`, ¿qué le pasa a la rama que no gana?
- [ ] Sigue ejecutándose en segundo plano
- [x] Se suelta y, por tanto, se cancela
- [ ] Se reintenta en la siguiente iteración desde donde iba
> Por eso importa que las ramas sean *cancel safe*.

? ¿Cuándo es correcto usar `std::sync::Mutex` en código asíncrono?
- [x] Cuando el cerrojo nunca se mantiene durante un `.await`
- [ ] Nunca
- [ ] Solo con `#[tokio::main(flavor = "current_thread")]`
> Es el caso habitual y lo que recomienda Tokio. `tokio::sync::Mutex` es para mantener el cerrojo mientras se espera.

? ¿Qué hace `spawn_blocking`?
- [ ] Convierte código bloqueante en asíncrono
- [x] Ejecuta el código bloqueante en un pool de hilos aparte para no ocupar los del runtime
- [ ] Bloquea el runtime hasta que termina
> El código sigue bloqueando, pero un hilo que no atiende tareas asíncronas.
```

## Autoevaluación

- [ ] Sé explicar qué es un future y por qué no avanza sin que alguien lo sondee.
- [ ] Sé por qué una llamada bloqueante dentro de una tarea es un error grave.
- [ ] Sé cuándo usar `tokio::sync::Mutex` y cuándo `std::sync::Mutex`.
- [ ] Puedo razonar qué se pierde si una rama de `select!` se cancela a medias.
- [ ] Sé qué hace `spawn_blocking` y cuándo lo necesito.
- [ ] Sé probar un *timeout* sin esperar tiempo real.

## Trampas habituales

- Canales sin límite: se llenan en silencio. Usa canales acotados y decide qué hacer cuando están llenos.
- Lanzar tareas y descartar su `JoinHandle`: los errores y los `panic` se pierden.
- Querer usar un trait con `async fn` como `dyn Trait`: usa genéricos o `async-trait`.
- Creer que más tareas siempre es más rápido: el cuello de botella suele estar fuera (base de datos, red, la pasarela).
- `Utc::now()` en la lógica: inyecta un reloj.

## Para profundizar

- *The Rust Programming Language*, capítulo 17 (async y await).
- [Tutorial de Tokio](https://tokio.rs/tokio/tutorial): *Spawning*, *Shared state*, *Channels*, *Select* y *Graceful shutdown*.
- [mini-redis](https://github.com/tokio-rs/mini-redis), `server.rs`: límite de conexiones con un semáforo y apagado ordenado.
- [Async Book](https://rust-lang.github.io/async-book/), para entender los futures por dentro.
- Alice Ryhl, *Actors with Tokio* (artículo), como alternativa a `Arc<Mutex<...>>`.

---

Anterior: [08 · Lifetimes y estado compartido](08-lifetimes-estado-compartido.md) · [Índice](README.md) · Siguiente: [10 · API REST con Axum](10-api-rest-axum.md)
