# 15 · Saga y servicios consumidores

<!-- course: phase="D · Sistema distribuido" hours="12-14" summary="Una saga coreografiada entre booking, payments, tickets y notifications: compensaciones, pago tardío, idempotencia por evento y por reserva, entradas firmadas con HMAC y pruebas bajo duplicados, desorden y reinicios." -->

**Rama:** `feature/m15-saga` · **OpenSpec:** [`m15-saga`](../../openspec/changes/archive/2026-12-10-m15-saga/proposal.md) · **Plan original:** [módulo 15](../plan/15-saga-servicios.md) · **Diagramas:** [la saga paso a paso](saga.md)

## Qué vas a aprender

- Cerrar un proceso de negocio entre varios servicios con una **saga coreografiada**: cada servicio reacciona a eventos y publica los suyos.
- Diseñar las **compensaciones** y los casos límite: pago rechazado, pago tardío, eventos duplicados o desordenados.
- Hacer idempotente cada paso, por identificador de evento **y** por identificador de negocio.
- Firmar entradas con HMAC-SHA256, verificarlas en **tiempo constante** y rotar las claves.
- Validar una entrada una sola vez, aunque dos puertas la lean a la vez.
- Probar un sistema distribuido: un bus en proceso para los casos deterministas y NATS real para el reinicio.
- Ver por qué un *trait* con `impl Future` no admite `dyn`, y cómo se reparten los eventos sin él.

## Puente desde Java

| Java | Rust |
|------|------|
| Axon, Temporal o Camunda para sagas | Coreografía a mano con eventos; para flujos complejos hay motores externos |
| `javax.crypto.Mac` con `HmacSHA256` | `hmac::Hmac<sha2::Sha256>` |
| `MessageDigest.isEqual` (tiempo constante) | `Mac::verify_slice` |
| `toString()` que oculta secretos | `impl Debug` escrito a mano |
| Testcontainers | `#[sqlx::test]` (una base por test) y NATS del `docker compose` |
| Awaitility | Un bucle con `tokio::time::timeout` |

## El problema: una compra, cuatro servicios

Vender una entrada son cuatro cambios en cuatro sitios: reservar las plazas (`booking`), cobrar (`payments`), emitir las entradas (`tickets`) y avisar al comprador (`notifications`). En un monolito con una sola base de datos sería una transacción: o todo, o nada. Con un servicio y unas tablas por paso, esa transacción **no existe**: ninguna base de datos puede deshacer un cobro hecho en una pasarela externa.

Hay dos formas de coordinar un proceso repartido:

| | Transacción distribuida (2PC, XA/JTA) | Saga |
|-|---------------------------------------|------|
| Idea | Un coordinador pregunta a todos «¿puedes?» y después ordena «confirmad» | Cada servicio hace su transacción local y anuncia el resultado |
| Mientras dura | Todos mantienen bloqueos esperando al coordinador | Nadie espera a nadie |
| Si un participante cae | Los demás quedan bloqueados | Los eventos esperan en el bus |
| Si un paso falla | *Rollback* automático de todos | Hay que programar una **compensación** por cada paso anterior |
| Estados intermedios | Invisibles | Visibles: una reserva puede verse «pendiente de pago» |
| Sirve con sistemas externos (una pasarela) | No | Sí |

Una **compensación** no es un *rollback*: es otra operación de negocio que anula el efecto de una anterior. Un cobro no se «deshace», se **reembolsa**. Una reserva no desaparece, pasa a **cancelada** y devuelve sus plazas. Queda rastro de las dos cosas.

Una saga se puede dirigir de dos maneras:

| | Coreografía (la de Taquilla) | Orquestación |
|-|------------------------------|--------------|
| Quién conoce el flujo completo | Nadie: cada servicio sabe a qué evento reacciona | Un orquestador, que envía órdenes y espera respuestas |
| Dónde se lee el proceso | Repartido por los servicios | En un único sitio |
| Acoplamiento | Bajo: solo a los eventos | Todos dependen del orquestador |
| Encaja cuando | Hay pocos pasos y el flujo es casi lineal | Hay muchas ramas, esperas largas o pasos manuales |
| Herramientas | Un bus de eventos | Temporal, Camunda, Axon |

La saga de Taquilla en un vistazo. Cada flecha es un evento que viaja por NATS; las discontinuas son los caminos de compensación:

```mermaid
flowchart LR
    booking1["booking<br/>reserva plazas"] -->|"SeatsReserved"| payments["payments<br/>cobra"]
    payments -->|"PaymentConfirmed"| booking2["booking<br/>marca pagada"]
    booking2 -->|"BookingPaid"| tickets["tickets<br/>emite entradas"]
    tickets -->|"TicketIssued"| done(["booking: emitida<br/>notifications: aviso"])
    payments -. "PaymentRejected" .-> cancel["booking<br/>cancela y devuelve plazas"]
    booking2 -. "el pago llegó tarde:<br/>RefundRequested" .-> refund["payments<br/>reembolsa"]
```

Como cada paso llega por un bus con entrega «al menos una vez» (capítulo 14), todos los pasos tienen que tolerar tres situaciones. Son el hilo conductor del capítulo:

| Situación | Ejemplo | Defensa |
|-----------|---------|---------|
| Duplicado | `SeatsReserved` llega dos veces | Idempotencia: por id de evento y por id de reserva |
| Desorden | `PaymentConfirmed` llega después de que la reserva caducara | Decidir según el estado actual y compensar: reembolso |
| Reinicio | El servicio muere a mitad de un paso | La transacción local se deshace y el evento se vuelve a entregar |

## La saga

Una saga sustituye a la transacción que no existe entre servicios: una secuencia de transacciones locales, cada una en su servicio, enlazadas por eventos. Si un paso falla, los anteriores no se deshacen solos: se **compensan** con otra transacción.

| Evento | Quién lo consume | Qué hace | Qué publica |
|--------|------------------|----------|-------------|
| `SeatsReserved` | `payments` | Cobra en la pasarela | `PaymentConfirmed` o `PaymentRejected` |
| `PaymentConfirmed` | `booking` | Pendiente → pagada, o pide reembolso si llegó tarde | `BookingPaid` o `RefundRequested` |
| `BookingPaid` | `tickets` | Emite las entradas firmadas | `TicketIssued` |
| `TicketIssued` | `booking` | Pagada → emitida | — |
| `PaymentRejected` | `booking` | **Compensación**: cancela y devuelve las plazas | `BookingCancelled` |
| `RefundRequested`, `BookingCancelled` | `payments` | Devuelve un cobro confirmado | `PaymentRefunded` |
| (el reloj) | `booking` | Caduca las reservas no pagadas | `BookingExpired` |
| `TicketIssued`, `BookingCancelled`, `BookingExpired`, `PaymentRefunded` | `notifications` | Avisa al comprador | — |

El anexo [La saga paso a paso](saga.md) dibuja el camino feliz y cada compensación.

**Una decisión respecto al plan.** El plan hacía que `tickets` reaccionara a `PaymentConfirmed`. Pero un pago puede llegar cuando la reserva ya ha caducado, y entonces `tickets` emitiría entradas para una reserva muerta. En Taquilla, `booking` es la autoridad sobre su reserva: recibe el pago, decide, y solo si la reserva sigue viva publica `BookingPaid`, que es lo que escucha `tickets`. Cada servicio sigue siendo dueño de sus datos.

**Coreografía u orquestación.** Aquí no hay un director: cada servicio sabe qué escuchar y qué publicar. Con cuatro servicios y un flujo casi lineal basta. Si aparecieran reembolsos parciales o varios proveedores de pago, un orquestador explícito (una máquina de estados que manda órdenes) sería más fácil de seguir.

> [!NOTE]
> **Una saga no da aislamiento.** Entre `SeatsReserved` y `TicketIssued`, cualquiera puede ver la reserva `pending` o `paid`: los estados intermedios son visibles. Lo que una transacción ACID esconde, una saga lo muestra, y el diseño tiene que contar con ello. Por eso el ciclo de vida del capítulo 03 tiene estados explícitos y no un booleano `pagada`.

## Los servicios

Cada servicio es un binario con su consumidor duradero, su registro en `processed_events` y sus tablas, creadas en [`0005_saga.sql`](../../migrations/0005_saga.sql#L7-L15 "create table charges"). Todos comparten una base de datos para simplificar el curso, pero cada uno toca solo lo suyo. En producción cada uno tendría la suya, y los eventos serían lo único que los une.

El arranque común (logs, conexión a PostgreSQL con migraciones, Ctrl+C y SIGTERM) está en el crate nuevo [`taquilla-service`](../../crates/service/src/lib.rs). [`bus::spawn_consumer`](../../crates/events/src/bus.rs#L150-L172 "pub async fn spawn_consumer") crea el consumidor duradero y lanza el bucle del capítulo 14. El [`main` de `payments`](../../services/payments/src/main.rs#L56-L98 "async fn main()") cabe en una pantalla:

```rust
let pool = connect_postgres(&require_env("DATABASE_URL")?).await?;
let js = bus::connect(&require_env("NATS_URL")?).await?;
let relay = bus::spawn_relay(pool.clone(), js.clone(), token.clone());
let handler = PaymentsHandler::new(SimulatedGateway, Duration::from_secs(2), Arc::new(SystemClock));
let consumer = bus::spawn_consumer(js, CONSUMER, &SUBJECTS, pool, handler, token.clone()).await?;
shutdown_signal().await;
token.cancel();          // termina el mensaje que tiene en la mano
consumer.await?;
relay.await?;
```

### `payments`: cobrar una vez

[`PaymentsHandler`](../../services/payments/src/saga.rs#L43-L49 "pub struct PaymentsHandler") es genérico sobre la pasarela del capítulo 09 (`G: PaymentGateway`), así que los tests usan una pasarela con guion. [`charge`](../../services/payments/src/saga.rs#L83-L128 "async fn charge") tiene **dos capas de idempotencia**:

1. **Por evento**, la de `process` del capítulo 14: el mismo `SeatsReserved` dos veces se aplica una.
2. **Por reserva**: la fila de `charges` tiene la reserva como clave primaria y se inserta **antes** de llamar a la pasarela, con `on conflict do nothing`. Un `SeatsReserved` republicado con otro identificador (por ejemplo, fuera de la ventana de deduplicación de JetStream) no inserta nada y no cobra.

```rust
let fresh = sqlx::query!(
    "insert into charges (booking_id, amount_cents, status) values ($1, $2, 'confirmed')
     on conflict (booking_id) do nothing", ...)
    .execute(&mut *tx).await?.rows_affected() == 1;
if !fresh { return Ok(()); }                       // ya cobrado
match charge_with_timeout(&self.gateway, booking_id, amount, self.timeout).await {
    Ok(_) => DomainEvent::PaymentConfirmed { booking_id },
    Err(PaymentError::Rejected) => /* status = 'rejected' */ DomainEvent::PaymentRejected { .. },
    Err(PaymentError::Timeout) => return Err(ChargeError::Timeout),   // rollback y reintento
};
```

Si la pasarela no contesta, el error deshace la transacción (también la fila) y el mensaje se reintentará. Si en realidad sí cobró, se cobraría dos veces. Una pasarela de verdad lo evita porque recibe una clave de idempotencia, que aquí sería el identificador de la reserva. La llamada a la pasarela ocurre **dentro** de la transacción: mantiene la fila bloqueada mientras dura, y así otra entrega simultánea del mismo evento espera en el `insert` en vez de cobrar en paralelo.

Cada cobro pasa casi todo su tiempo esperando a la pasarela, así que `payments` atiende varios eventos a la vez: [`with_concurrency`](../../services/payments/src/saga.rs#L71-L81 "pub fn with_concurrency") fija el límite del capítulo 14 con `PAYMENTS_CONCURRENCY` (8 por defecto, por debajo de las 10 conexiones del *pool*, porque cada cobro en curso ocupa una). De uno en uno, 200 reservas tardaban 47 s en cobrarse; de ocho en ocho, 6,5 s. Es seguro porque cada reserva tiene su fila en `charges`; y si una devolución adelanta a su cobro, no encuentra nada que devolver, y `booking` la vuelve a pedir cuando el `PaymentConfirmed` tardío llega a una reserva ya cancelada.

[`refund`](../../services/payments/src/saga.rs#L130-L155 "async fn refund") devuelve el dinero con un `update ... where status = 'confirmed' returning amount_cents`. Un cobro rechazado, uno ya devuelto o uno que nunca existió no coinciden, así que pedirlo dos veces devuelve una.

### `booking`: decidir y compensar

[`BookingHandler`](../../services/booking/src/saga.rs#L45-L100 "impl BookingHandler") recibe los eventos de `payments` y `tickets` (y, desde la versión 1.2.0, el `ShowPublished` del catálogo, con el que da de alta las sesiones en su inventario). Para aplicarlos dentro de la transacción del consumidor, el almacén expone funciones que reciben la conexión: [`settle_payment`](../../services/booking/src/store.rs#L454-L480 "pub async fn settle_payment"), [`cancel_in`](../../services/booking/src/store.rs#L482-L533 "pub async fn cancel_in") e [`issue_in`](../../services/booking/src/store.rs#L535-L554 "pub async fn issue_in"). Los métodos de `BookingStore` que usa gRPC abren su transacción y llaman a esas mismas funciones.

`settle_payment` devuelve un [`Settlement`](../../services/booking/src/store.rs#L442-L452 "pub enum Settlement"), no un error, cuando el pago no se puede aplicar:

```rust
match current_state(&booking, now) {
    BookingState::Pending => { mark_paid(..).await?; Ok(Settlement::Paid) }          // BookingPaid
    BookingState::Paid | BookingState::Issued => Ok(Settlement::AlreadyPaid),         // duplicado
    BookingState::Expired | BookingState::Cancelled => {                              // pago tardío
        announce(tx, DomainEvent::RefundRequested { booking_id: id }, ..).await?;
        Ok(Settlement::RefundRequested)
    }
}
```

El dinero ya se cobró, así que rechazar el evento no arreglaría nada: hay que devolverlo. `current_state` considera caducada una reserva pendiente cuyo plazo ha vencido aunque el trabajo de expiración aún no haya pasado.

La compensación por pago rechazado es `cancel_in`. Si la reserva ya estaba cancelada o caducada, la transición es inválida y el *handler* lo trata como hecho: las plazas ya volvieron. **Compensar dos veces no devuelve plazas dos veces**, porque la comprobación de estado y el `update inventory` van en la misma transacción, con la fila bloqueada.

> [!IMPORTANT]
> **Un `match` que obliga a decidir.** El *handler* de `booking` termina con `_ => Ok(())`, pero los de dentro no tienen comodín: `Settlement` tiene tres variantes y las tres están escritas. Si mañana se añadiera `Settlement::PartiallyPaid`, el compilador señalaría cada `match` que no la contempla. En Java, un `switch` sobre un `enum` sin `default` solo avisa (y desde Java 21, con *sealed* y *pattern matching*, también obliga). En Rust, la exhaustividad es la regla para todos los `enum`, y los errores son valores (`Result<Settlement, BookingError>`), así que el compilador también ve qué fallos se están ignorando.

### `tickets`: entradas que no se pueden falsificar

[`issue`](../../services/tickets/src/saga.rs#L39-L67 "pub async fn issue") inserta las entradas numeradas (`position` 1, 2, …) con `unique (booking_id, position)` y `on conflict do nothing returning id`. Si `BookingPaid` llega dos veces, la segunda no inserta nada y no se publica otro `TicketIssued`.

Antes de ver el código, qué es una firma **HMAC**. Una función *hash* como SHA-256 convierte cualquier dato en un resumen de 32 bytes, pero cualquiera puede calcularlo. Un HMAC mezcla el dato con una **clave secreta** antes de resumirlo: solo quien tiene la clave puede producir ese resumen, y solo quien la tiene puede comprobarlo. Sirve para demostrar que un dato lo emitió quien dice y que nadie lo ha cambiado.

```mermaid
flowchart TB
    subgraph emitir ["Al emitir (tickets)"]
        direction LR
        id1["id de la entrada"] --> h1["HMAC-SHA256"]
        k1["clave secreta k2"] --> h1
        h1 --> code["Código del QR:<br/>id . k2 . firma"]
    end
    subgraph validar ["En la puerta (tickets)"]
        direction LR
        code2["Código leído:<br/>id . k2 . firma"] --> h2["recalcula el HMAC del id<br/>con la clave k2"]
        h2 --> cmp{"¿Coincide con la firma?<br/>(tiempo constante)"}
        cmp -->|"sí"| ok["auténtica: consulta la base"]
        cmp -->|"no"| bad["falsa: se rechaza<br/>sin tocar la base"]
    end
    code -. "impreso en el QR" .-> code2
```

Un **QR** es solo una forma de escribir un texto para que lo lea una cámara. La seguridad no está en el dibujo, sino en que el texto lleve una firma que no se puede inventar.

El código del QR es `<id de la entrada>.<id de la clave>.<firma>`, y la firma es un HMAC-SHA256 del identificador con una clave que solo conoce `tickets`. La puerta puede comprobar una entrada sin preguntar a nadie, y nadie sin la clave puede fabricar una. Lo hace [`SigningKeys`](../../services/tickets/src/signing.rs#L50-L55 "pub struct SigningKeys"):

```rust
pub fn verify(&self, code: &str) -> Result<Uuid, InvalidCode> {
    let (ticket, key, signature) = /* separar por '.' */;
    let secret = self.keys.get(key).ok_or(InvalidCode::UnknownKey)?;
    mac(secret, ticket)
        .verify_slice(&signature)              // tiempo constante
        .map_err(|_| InvalidCode::BadSignature)?;
    Ok(ticket)
}
```

- **Tiempo constante.** `verify_slice` compara todos los bytes siempre. Un `==` pararía en el primer byte distinto, y midiendo muchos intentos un atacante podría deducir la firma byte a byte.
- **Rotación de claves.** [`parse`](../../services/tickets/src/signing.rs#L70-L101 "pub fn parse") lee `TICKETS_KEYS` (`k2:hex,k1:hex`). La primera firma y todas verifican: al rotar, las entradas ya vendidas siguen valiendo ([test](../../services/tickets/src/signing.rs#L182-L192 "fn rotation_keeps_old_tickets_valid")).
- **Claves fuera del código**, de 32 bytes como mínimo. Y un [`impl Debug`](../../services/tickets/src/signing.rs#L57-L67 "impl std::fmt::Debug for SigningKeys") escrito a mano que imprime los identificadores de las claves, nunca los secretos. `#[derive(Debug)]` los habría volcado en el primer log.

[`validate`](../../services/tickets/src/api.rs#L130-L176 "async fn validate") es la puerta: primero la firma, sin tocar la base (una entrada falsa no cuesta ni una consulta), y después un único `update`:

```sql
update tickets set used_at = now()
 where id = $1 and used_at is null
returning booking_id, session_id
```

Si dos puertas leen la misma entrada a la vez, PostgreSQL bloquea la fila durante el primer `update`. El segundo vuelve a evaluar el `where` y ya no coincide: la misma técnica que el `update` condicional del capítulo 12. El test [`two_doors_at_once_let_one_in`](../../services/tickets/tests/api.rs#L105-L132 "async fn two_doors_at_once_let_one_in") lanza ocho validaciones simultáneas y solo una entra. La API responde 200, 409 (ya usada), 403 (firma falsa) o 404, y además sirve el QR en SVG con el crate `qrcode`.

### `notifications`

[`notice`](../../services/notifications/src/lib.rs#L24-L67 "pub fn notice") es una función pura que decide qué decir para cada evento, y [`notify`](../../services/notifications/src/lib.rs#L69-L89 "pub async fn notify") lo registra en la tabla `notifications` y en el log. Enviar correo de verdad (con `lettre`, por ejemplo) iría en `notify`. Los eventos no llevan datos personales: el mensaje nombra la reserva y nada más.

## Probar una saga

Los fallos interesantes de un sistema distribuido (duplicados, desorden, caídas) son difíciles de provocar con el bus real. El crate [`taquilla-saga-tests`](../../tests/saga/src/lib.rs) monta los cuatro consumidores sobre una base y un **bus en proceso** que controla el test: [`Saga::settle`](../../tests/saga/src/lib.rs#L254-L282 "pub async fn settle") publica el outbox en un `Vec` y entrega cada evento a quien lo escucha, hasta que no queda nada.

> [!IMPORTANT]
> **Por qué no hay un `Vec<Box<dyn Handler>>`.** [`Handler::handle`](../../crates/events/src/consumer.rs#L21-L42 "pub trait Handler") devuelve `impl Future`, y cada implementación devuelve un tipo de futuro distinto que solo conoce el compilador. Un `dyn Handler` necesitaría saber su tamaño y su tabla de métodos sin conocer el tipo concreto, así que el *trait* no es *dyn-compatible*. [`Saga::deliver`](../../tests/saga/src/lib.rs#L214-L252 "pub async fn deliver") llama a cada consumidor por su nombre; con muchos consumidores, la salida sería un *trait* auxiliar que devuelva `Pin<Box<dyn Future + Send + '_>>`, que es lo que hace `#[async_trait]`. En Java la pregunta no existe: todo objeto vive en el *heap* y toda llamada a una interfaz es dinámica.

Las pruebas de [`tests/saga.rs`](../../tests/saga/tests/saga.rs):

| Test | Comprueba |
|------|-----------|
| [`a_paid_booking_ends_with_its_tickets`](../../tests/saga/tests/saga.rs#L50-L67 "async fn a_paid_booking_ends_with_its_tickets") | El camino feliz: emitida, cobro confirmado, dos entradas y un aviso |
| [`the_same_event_five_times_charges_once_and_issues_once`](../../tests/saga/tests/saga.rs#L69-L102 "async fn the_same_event_five_times_charges_once_and_issues_once") | Todos los eventos entregados cinco veces más, y un `SeatsReserved` republicado con otro id: un cobro y un juego de entradas |
| [`a_rejected_payment_gives_the_places_back`](../../tests/saga/tests/saga.rs#L104-L144 "async fn a_rejected_payment_gives_the_places_back") | La compensación devuelve las plazas, y repetirla no devuelve más |
| [`a_late_payment_is_refunded_and_the_booking_stays_expired`](../../tests/saga/tests/saga.rs#L146-L170 "async fn a_late_payment_is_refunded_and_the_booking_stays_expired") | Pago tardío: la reserva sigue caducada y el dinero se devuelve |
| [`an_event_that_overtakes_its_booking_is_retried`](../../tests/saga/tests/saga.rs#L172-L222 "async fn an_event_that_overtakes_its_booking_is_retried") | Desorden: `PaymentRejected` llega antes de que la reserva sea visible; falla sin dejar rastro y el reintento funciona |
| [`every_booking_converges_and_the_invariants_hold`](../../tests/saga/tests/saga.rs#L224-L273 "async fn every_booking_converges_and_the_invariants_hold") | Dieciséis compradores, rechazos y caducidades mezclados: todas las reservas terminan en un estado final |

Al final de cada una se comprueban los invariantes con [`violations`](../../tests/saga/src/lib.rs#L285-L329 "pub async fn violations"), cuatro consultas SQL que deben devolver cero filas:

```text
entradas por sesión ≤ aforo de la sesión
plazas vendidas = suma de las reservas vivas (pending, paid, issued)
reserva emitida ⇔ tiene exactamente `quantity` entradas
reserva pagada o emitida ⇔ su cobro está confirmado
```

La pasarela con guion, [`ScriptedGateway`](../../tests/saga/src/lib.rs#L79-L147 "pub struct ScriptedGateway .. impl PaymentGateway for ScriptedGateway"), rechaza las reservas que se le indican y cuenta cada cobro. Suelta su `Mutex` **antes** de construir el futuro: lo mismo que el capítulo 14 explicaba sobre `Send`, ahora en código.

**Reinicio con NATS real.** [`tests/restart.rs`](../../tests/saga/tests/restart.rs#L35-L142 "async fn payments_restarts_mid_batch_without_losing_or_repeating_charges") publica veinte `SeatsReserved` en JetStream, arranca el consumidor de `payments`, lo para tras unos pocos cobros y lo vuelve a arrancar con el **mismo nombre duradero**. Al final hay veinte cobros y la pasarela recibió exactamente veinte llamadas. Los mensajes que el primer arranque había recibido y no confirmó vuelven tras `ack_wait`, y `processed_events` impide procesar dos veces los que sí terminó.

**Testcontainers.** El plan proponía `testcontainers` para levantar PostgreSQL y NATS en cada test. Taquilla usa `#[sqlx::test]`, que crea una base por test en el PostgreSQL del `docker compose`, y el NATS del mismo `compose`, que el CI arranca igual. Es más rápido, y el resultado es el mismo: servicios reales, sin dobles.

## Así evolucionó

- `DomainEvent` ganó `BookingPaid`, `RefundRequested` y `PaymentRefunded`, y `BookingCancelled` un `reason` opcional.
- `BookingStore::confirm_payment` publica `BookingPaid`, y `cancel` delega en `cancel_in`.
- `payments` dejó de ser el programa de práctica del capítulo 09, que pasa a [`examples/charge_queue.rs`](../../services/payments/examples/charge_queue.rs).
- `bus` separa `connect_optional`, `spawn_relay` y `spawn_consumer`.
- En la versión 1.2.0 las plazas vendidas pasaron de `sessions.sold`, del catálogo, a la tabla `inventory` de booking. Los tests de la saga lo reflejan: antes de vender, [`session`](../../tests/saga/src/lib.rs#L36-L77 "pub async fn session") publica el espectáculo y entrega su `ShowPublished` al consumidor `booking`, como haría el bus.

> **Así evolucionó.** En el [capítulo 16](16-observabilidad-produccion.md), los `main` de los cuatro servicios leen un `struct Config` con `config::from_env`, `init_tracing` se convierte en `telemetry::init` (logs JSON y trazas OTLP), cada servicio publica `/health`, `/ready` y `/metrics`, y cada mensaje del bus se procesa dentro de un *span* con su `correlation_id`.

## Pruébalo tú

```bash
git switch feature/m15-saga
docker compose up -d postgres nats
export DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla NATS_URL=nats://localhost:4222
export TICKETS_KEYS=k1:$(openssl rand -hex 32)
cargo test -p taquilla-saga-tests -- --ignored
cargo run -p taquilla-booking &  cargo run -p taquilla-payments &
cargo run -p taquilla-tickets &  cargo run -p taquilla-notifications &
env -u NATS_URL cargo run -p taquilla-gateway &
curl -s -X POST localhost:8080/bookings -H 'content-type: application/json' \
     -H 'idempotency-key: saga-1' -d '{"session_id": "9c3d2b7a-0000-4000-8000-000000000002", "quantity": 2}'
curl -s localhost:8080/bookings/<id>                 # issued (o cancelled: la pasarela rechaza 1 de cada 10)
curl -s localhost:3002/bookings/<id>/tickets         # entradas con su código
curl -s -X POST localhost:3002/tickets/validate -H 'content-type: application/json' -d '{"code": "<code>"}'
```

Experimentos:

1. Para `payments`, haz tres reservas, espera a que caduquen (o pon `hold` a un minuto) y vuelve a arrancarlo. ¿Qué avisos aparecen en `notifications`?
2. Cambia `verify_slice` por una comparación con `==` de los bytes. Los tests pasan. ¿Por qué es peor de todos modos?
3. Cancela por gRPC una reserva **pagada** antes de que `tickets` emita las entradas. ¿Qué hace `payments`? ¿Y `booking` cuando llega `TicketIssued`?
4. Quita el `on conflict` de `charges` y entrega un `SeatsReserved` con otro identificador de evento. ¿Qué test falla?
5. Rota la clave: arranca `tickets` con `TICKETS_KEYS=k2:...,k1:...`. ¿Siguen entrando las entradas firmadas con `k1`?

## Comprueba lo que sabes

```quiz
? ¿Qué sustituye al aislamiento de una transacción en una saga?
- [ ] Un bloqueo distribuido entre servicios
- [x] Estados intermedios visibles y compensaciones
- [ ] El commit en dos fases
> Cada paso confirma su transacción local. Si uno falla, otra transacción compensa los anteriores, y mientras tanto los estados intermedios se ven.

? Llega `PaymentConfirmed` de una reserva que ya caducó. ¿Qué hace booking?
- [ ] La marca como pagada
- [ ] Rechaza el evento para que vaya a la cola de cartas muertas
- [x] La deja caducada y publica `RefundRequested`
> El dinero ya se cobró. Rechazar el evento no lo devuelve; pedir el reembolso, sí.

? ¿Por qué payments guarda la fila de `charges` antes de llamar a la pasarela?
- [ ] Para que la consulta sea más rápida
- [x] Para que un segundo evento sobre la misma reserva no cobre otra vez, aunque traiga otro id
- [ ] Porque la pasarela lo exige
> `processed_events` deduplica por evento; la clave primaria de `charges`, por reserva. Son dos capas distintas.

? ¿Por qué la firma se compara con `verify_slice` y no con `==`?
- [ ] Porque `==` no compila con slices
- [x] Porque `==` tarda distinto según dónde esté el primer byte diferente, y eso filtra información
- [ ] Porque `verify_slice` es más rápido
> Una comparación en tiempo constante tarda lo mismo acierte o falle, así que medir el tiempo no revela nada.
```

## Autoevaluación

- [ ] Explico por qué una saga no da aislamiento y qué lo sustituye.
- [ ] Todas las acciones de los consumidores son idempotentes, y lo he comprobado con una prueba.
- [ ] Sé qué ocurre si cualquier servicio muere en cualquier punto del flujo.
- [ ] Sé por qué la verificación de la firma debe ser de tiempo constante.
- [ ] El sistema converge: ninguna reserva queda para siempre en `pending`.

## Trampas habituales

- Compensaciones que dependen de que otro servicio esté disponible en ese momento: deben poder reintentarse.
- Confiar en el orden de entrega entre temas distintos.
- Incluir datos personales en eventos y logs sin necesidad.
- Comparar firmas con `==`.
- `#[derive(Debug)]` en un tipo que guarda secretos.
- Idempotencia solo por evento cuando el mismo hecho puede llegar con dos identificadores.

## Para profundizar

- [Saga](https://microservices.io/patterns/data/saga.html) e [Idempotent Consumer](https://microservices.io/patterns/communication-style/idempotent-consumer.html).
- [`hmac`](https://docs.rs/hmac) y [`sha2`](https://docs.rs/sha2), de RustCrypto; [`qrcode`](https://docs.rs/qrcode).
- [Ataques de temporización](https://codahale.com/a-lesson-in-timing-attacks/), el artículo clásico de Coda Hale.
- [Dyn compatibility](https://doc.rust-lang.org/reference/items/traits.html#dyn-compatibility) en la referencia de Rust.
- *Effective Rust*, ítem 30: más tipos de test que los unitarios.

---

Anterior: [14 · Eventos de dominio y bus de mensajes](14-eventos-bus-outbox.md) · [Índice](README.md) · Siguiente: [16 · Observabilidad y producción](16-observabilidad-produccion.md)
