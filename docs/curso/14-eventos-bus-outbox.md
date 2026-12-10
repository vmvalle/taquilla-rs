# 14 · Eventos de dominio y bus de mensajes

<!-- course: phase="D · Sistema distribuido" hours="12-14" summary="Eventos de dominio como enum serializado, outbox transaccional, relay a NATS JetStream, entrega al menos una vez, consumidores idempotentes y cola de cartas muertas." -->

**Rama:** `feature/m14-events` · **OpenSpec:** [`m14-events`](../../openspec/changes/archive/2026-12-10-m14-events/proposal.md) · **Plan original:** [módulo 14](../plan/14-eventos-bus-outbox.md)

## Qué vas a aprender

- Modelar los eventos de dominio como un `enum` y serializarlo con *adjacent tagging*.
- Versionar un evento y hacerlo evolucionar sin romper a quien ya lo consume.
- Escribir el evento en la **misma transacción** que el cambio (patrón *transactional outbox*).
- Llevar los eventos al bus con un *relay* que respeta el orden y se apaga de forma ordenada.
- Publicar y consumir con NATS JetStream: *stream*, consumidores duraderos y deduplicación.
- Entender por qué la entrega es **al menos una vez** y cómo lo compensa un consumidor idempotente.
- Decidir entre `ack`, `nak` y `term`, y mandar a la **cola de cartas muertas** lo que no se puede procesar.
- Entender por qué el compilador exige que un futuro sea `Send`.

## Puente desde Java

| Java | Rust |
|------|------|
| Spring Cloud Stream / Spring Kafka | `async-nats` directamente, detrás de un *trait* propio ([`Publisher`](../../crates/events/src/outbox.rs#L73-L80 "pub trait Publisher")) |
| Jackson `@JsonTypeInfo` + `@JsonSubTypes` | `#[serde(tag = "type", content = "data")]` en un `enum` |
| `@KafkaListener` | Un bucle `while let Some(message) = messages.next().await` en una tarea |
| Debezium / outbox con CDC | Un *relay* propio con `for update skip locked` |
| `@Transactional` que también publica | Insertar en `outbox` dentro de la **misma** transacción SQL |
| *Consumer group* de Kafka | Consumidor duradero (*durable*) de JetStream |
| `DefaultErrorHandler` + `DeadLetterPublishingRecoverer` | [`RetryPolicy::verdict`](../../crates/events/src/consumer.rs#L139-L167 "pub fn verdict") y el tema `taquilla.dlq.<consumidor>` |

**NATS JetStream o Kafka.** Taquilla usa NATS JetStream porque es un solo binario, se arranca en un segundo y su cliente (`async-nats`) es Rust puro y asíncrono. Kafka conviene si ya lo operas y necesitas retención larga o reprocesar millones de mensajes; en Rust se usa con `rdkafka`, que envuelve la biblioteca C `librdkafka`. Los patrones de este capítulo (outbox, idempotencia, DLQ) valen igual para los dos, y el *trait* `Publisher` permitiría cambiar de bus sin tocar el *relay*.

## Qué es una arquitectura dirigida por eventos

Hasta ahora los servicios se han hablado con **llamadas**: el `gateway` llama a `booking` y espera la respuesta. Eso acopla a los dos: si `booking` está caído, el `gateway` falla. Y si al reservar hubiera que avisar a pagos, a entradas y a notificaciones, `booking` tendría que conocerlos a todos, llamarlos uno a uno y decidir qué hacer cuando alguno no responde.

La alternativa es que `booking` **anuncie lo que ha pasado** («se han reservado plazas») y no sepa quién lo escucha. Ese anuncio es un **evento**, y viaja por un **bus de mensajes**: un servidor intermedio que recibe los eventos, los guarda y los entrega a quien esté interesado.

```mermaid
flowchart LR
    subgraph sync ["Llamadas: el emisor conoce a todos y espera"]
        direction LR
        b1["booking"] -->|"1"| p1["payments"]
        b1 -->|"2"| t1["tickets"]
        b1 -->|"3"| n1["notifications"]
    end
    subgraph async ["Eventos: el emisor publica y sigue"]
        direction LR
        b2["booking"] -->|"SeatsReserved"| bus[["Bus de mensajes"]]
        bus -.-> p2["payments"]
        bus -.-> n2["otros, hoy o mañana"]
    end
```

| | Llamada (REST, gRPC) | Evento |
|-|----------------------|--------|
| El emisor dice | «Haz esto» (una orden) | «Ha pasado esto» (un hecho, en pasado) |
| Espera respuesta | Sí | No |
| Si el receptor está caído | La llamada falla | El evento espera en el bus |
| Quién conoce a quién | El emisor al receptor | El receptor al evento |
| Añadir un interesado | Hay que cambiar el emisor | No se toca el emisor |
| Precio | Acoplamiento | Consistencia **eventual**: los demás se enteran un poco después, y hay que contar con duplicados y desorden |

### NATS y JetStream

**NATS** es un servidor de mensajería pequeño y rápido: un único binario que se arranca en un segundo. **JetStream** es su módulo de persistencia: guarda los mensajes en disco y recuerda qué ha recibido cada consumidor. Si conoces Kafka o RabbitMQ, los conceptos se corresponden:

| NATS JetStream | Qué es | Kafka | RabbitMQ |
|----------------|--------|-------|----------|
| *Subject* (tema) | El nombre con el que se publica un mensaje, con niveles separados por puntos: `taquilla.booking.seats_reserved` | *Topic* | *Routing key* |
| Comodines `*` y `>` | Suscribirse a varios temas: `*` vale por un nivel y `>` por todos los que sigan | — | Patrones de un *topic exchange* |
| *Stream* | El almacén persistente de los mensajes de unos temas | El *log* de un *topic* | Una cola duradera |
| Consumidor (*consumer*) | Un lector con memoria: JetStream guarda por dónde va | *Consumer group* y su *offset* | Una cola con sus *acks* |
| Consumidor duradero | Un consumidor con nombre, que sobrevive a los reinicios del servicio | *Consumer group* con nombre | Cola duradera |
| `ack` | «Procesado: no me lo vuelvas a enviar» | Confirmar el *offset* | `basic.ack` |
| `nak` | «No he podido: reenvíamelo más tarde» | No confirmar | `basic.nack` con *requeue* |
| `term` | «No lo reenvíes nunca» | — | `basic.reject` sin *requeue* |

```mermaid
flowchart LR
    relay["relay de booking"] -->|"publica en<br/>taquilla.booking.seats_reserved"| stream
    subgraph js ["NATS JetStream"]
        stream[("Stream TAQUILLA<br/>guarda todo lo publicado<br/>en taquilla.>")]
        c1["Consumidor duradero «payments»<br/>recuerda por dónde va"]
        c2["Consumidor duradero «notifications»"]
        stream --> c1
        stream --> c2
    end
    c1 -->|"entrega"| payments["payments"]
    payments -. "ack / nak / term" .-> c1
    c2 -->|"entrega"| notifications["notifications"]
```

Cada consumidor duradero lleva su propia cuenta de lo que ha confirmado. Si `payments` está caído una hora, al volver recibe lo que se perdió, sin afectar a los demás.

### Garantías de entrega

Entre «publicar» y «procesar» hay una red y dos procesos que pueden morir en cualquier momento. Un bus solo puede prometer una de estas garantías:

| Garantía | Significa | Riesgo | Cuándo vale |
|----------|-----------|--------|-------------|
| Como mucho una vez | Se envía y no se reintenta | Se pierden mensajes | Métricas, datos que se renuevan solos |
| **Al menos una vez** | Se reenvía hasta recibir el `ack` | Llegan **duplicados** | Casi siempre: es la de Taquilla |
| Exactamente una vez | Ni pérdidas ni duplicados | No existe de extremo a extremo: se aproxima con la anterior más **consumidores idempotentes** | — |

Todo el capítulo sale de esa tabla. Para no perder eventos hace falta el *outbox*. Como el *outbox* y los reintentos producen duplicados, hace falta la idempotencia. Y como algún mensaje no se podrá procesar nunca, hace falta la cola de cartas muertas.

### Vocabulario del capítulo

| Término | Qué es |
|---------|--------|
| Evento de dominio | Un hecho del negocio que ya ocurrió, con nombre en pasado: `SeatsReserved` |
| Productor / consumidor | Quien publica un evento / quien lo recibe y reacciona |
| *Outbox* (bandeja de salida) | Una tabla donde el evento se guarda en la misma transacción que el cambio que describe |
| *Relay* (repetidor) | La tarea que lee el *outbox* y publica en el bus |
| Consumidor idempotente | Uno que da el mismo resultado si recibe el mismo evento dos veces |
| DLQ (*dead letter queue*, cola de cartas muertas) | Donde se apartan los mensajes que no se han podido procesar, para revisarlos a mano |
| Mensaje venenoso (*poison message*) | Un mensaje que falla siempre, por muchas veces que se reintente |
| Consistencia eventual | Los servicios no ven el cambio a la vez, pero acaban coincidiendo |

## El sobre y el catálogo de eventos

El crate nuevo [`taquilla-events`](../../crates/events/src/lib.rs) empieza por lo que viaja. [`Envelope<T>`](../../crates/events/src/event.rs#L13-L31 "pub struct Envelope") es el sobre, igual para todos los eventos:

```rust
pub struct Envelope<T> {
    pub id: Uuid,                        // único: base de la idempotencia
    pub version: u16,                    // versión del esquema
    pub correlation_id: Option<String>,  // el x-correlation-id de la petición original
    pub occurred_at: DateTime<Utc>,
    pub data: T,
}
```

Es genérico sobre el contenido: en el bus viaja `Envelope<DomainEvent>`, pero un test podría envolver cualquier cosa serializable. [`DomainEvent`](../../crates/events/src/event.rs#L47-L144 "pub enum DomainEvent") enumera todo lo que Taquilla anuncia:

```compare
--- java
@JsonTypeInfo(use = Id.NAME, include = As.PROPERTY, property = "type")
@JsonSubTypes({
    @Type(value = SeatsReserved.class, name = "seats_reserved"),
    @Type(value = BookingExpired.class, name = "booking_expired"),
    // ... uno por subtipo, y que no se olvide ninguno
})
public sealed interface DomainEvent permits SeatsReserved, BookingExpired { }

public record BookingExpired(UUID bookingId) implements DomainEvent { }
--- rust
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum DomainEvent {
    SeatsReserved { booking_id: BookingId, session_id: SessionId, quantity: u32,
                    amount_cents: i64, expires_at: Option<DateTime<Utc>> },
    BookingExpired { booking_id: BookingId },
    // ...
}
```

En JSON, la variante va en `"type"` y sus campos en `"data"`:

```json
{"id": "…", "version": 1, "occurred_at": "…",
 "data": {"type": "booking_expired", "data": {"booking_id": "…"}}}
```

Es el mismo *adjacent tagging* que usó `Capacity` en el capítulo 06. Cada evento sabe a qué tema del bus va con [`subject`](../../crates/events/src/event.rs#L214-L230 "pub const fn subject"), con la forma `taquilla.<servicio>.<evento>`. Es un `match` sin brazo comodín: si mañana se añade una variante, el compilador señala `subject` y cualquier otro `match` hasta que la atiendas.

**Los eventos llevan lo mínimo.** `SeatsReserved` dice qué reserva, qué sesión, cuántas plazas y cuánto cobrar. No lleva una foto de toda la reserva: eso ataría a cada consumidor al modelo interno de `booking`.

Hay una excepción pensada. Desde la versión 1.2.0, `ShowPublished` lleva, por cada sesión, su aforo, su precio base y el tipo de espectáculo ([`PublishedSession`](../../crates/events/src/event.rs#L146-L160 "pub struct PublishedSession")). Es la **transferencia de estado en el evento** (*event-carried state transfer*): `booking` necesita esos datos para vender y los guarda en su propia tabla `inventory`, así que no tiene que leer las tablas del catálogo ni llamarlo en cada reserva. Se transporta solo lo que el consumidor necesita, no el espectáculo entero.

### Evolucionar un evento

[Los tests de `event.rs`](../../crates/events/src/event.rs#L233-L327 "mod tests") fijan las reglas:

- **Añadir un campo opcional es compatible.** `expires_at` llegó después de la primera versión. Con `#[serde(default)]`, un JSON antiguo sin ese campo se lee como `None` (test [`reads_an_older_event_without_the_new_optional_fields`](../../crates/events/src/event.rs#L274-L302 "fn reads_an_older_event_without_the_new_optional_fields")).
- **Añadir una lista también.** Las sesiones de `ShowPublished` llegaron en la 1.2.0 con `#[serde(default, skip_serializing_if = "Vec::is_empty")]`: un evento antiguo se lee con la lista vacía (test [`reads_an_older_show_published_without_sessions`](../../crates/events/src/event.rs#L304-L312 "fn reads_an_older_show_published_without_sessions")).
- **Renombrar o quitar un campo rompe** a quien lo lea. Si hace falta, se crea un evento nuevo.
- **`version` sube cuando cambia el significado**, no cuando se añade un campo opcional.
- **Un tipo desconocido es un error**, no un valor silencioso (test [`an_unknown_event_type_is_an_error`](../../crates/events/src/event.rs#L314-L318 "fn an_unknown_event_type_is_an_error")). El consumidor lo tratará como mensaje ilegible.

## El problema: guardar y luego publicar

El código ingenuo es este:

```rust
tx.commit().await?;          // 1. la reserva queda guardada
bus.publish(event).await?;   // 2. se anuncia
```

Entre 1 y 2 el proceso puede morir, o el bus puede estar caído: la reserva existe y nadie se entera. Al revés (publicar y luego guardar) es peor: se anuncia una reserva que quizá nunca se guarde. Y publicar **dentro** de la transacción «para ir más rápido» tampoco sirve: si el `commit` falla después de publicar, el evento ya salió. No hay transacción que abarque a la vez PostgreSQL y NATS.

## El *outbox*: el evento es una fila más

La salida es no hablar con el bus en la transacción. El evento se **inserta en la tabla `outbox`** junto al cambio que describe, en la misma transacción. O se confirman los dos, o ninguno. Después, otra tarea (el *relay*) copia las filas pendientes al bus.

```mermaid
sequenceDiagram
    participant G as gRPC
    participant S as BookingStore
    participant P as PostgreSQL
    participant R as Relay
    participant N as NATS JetStream
    G->>S: reserve
    S->>P: begin
    S->>P: update inventory / insert bookings
    S->>P: insert into outbox (SeatsReserved)
    S->>P: commit
    loop cada 250 ms
        R->>P: select ... from outbox where published_at is null for update skip locked
        R->>N: publish (Nats-Msg-Id = id del evento)
        N-->>R: ack: guardado
        R->>P: update outbox set published_at = now()
    end
```

[`enqueue`](../../crates/events/src/outbox.rs#L22-L55 "pub async fn enqueue") recibe la conexión de la transacción (`&mut PgConnection`) e inserta todos los eventos en una sola sentencia con `unnest`, como hizo el catálogo con las sesiones en el capítulo 11. En `booking`, [`announce`](../../services/booking/src/store.rs#L588-L599 "async fn announce") la envuelve, y cada cambio de estado escribe su evento antes del `commit`:

| Operación | Evento | Dónde |
|-----------|--------|-------|
| Reservar | `SeatsReserved` | [`BookingStore::reserve`](../../services/booking/src/store.rs#L211-L303 "pub async fn reserve") |
| Cancelar | `BookingCancelled` | [`BookingStore::cancel`](../../services/booking/src/store.rs#L332-L349 "pub async fn cancel") |
| Caducar | `BookingExpired` | [`release_expired`](../../services/booking/src/expiration.rs#L29-L111 "pub async fn release_expired") |
| Publicar un espectáculo | `ShowPublished` | [`PgRepository::publish`](../../services/catalog/src/repository/postgres.rs#L163-L221 "async fn publish(&self, show: Show)") |

Una reserva repetida con la misma clave de idempotencia, o una que falla por falta de aforo, no escribe nada: el evento solo existe si el cambio existe. `release_expired`, que en el capítulo 12 era una sola sentencia sin transacción explícita, ahora abre una para que la expiración y sus eventos vayan juntos. La CTE devuelve además los identificadores de las reservas caducadas (`array_agg(id)`).

## El *relay*

[`publish_pending`](../../crates/events/src/outbox.rs#L93-L157 "pub async fn publish_pending") hace una pasada:

```rust
let rows = sqlx::query!(
    "select id, subject, payload from outbox
      where published_at is null
      order by seq
      limit $1
        for update skip locked", batch).fetch_all(&mut *tx).await?;

for row in rows {
    if let Err(error) = publisher.publish(message).await {
        failure = Some(error);
        break;                      // ni uno más: el orden se respeta
    }
    sent.push(row.id);
}
// update outbox set published_at = now() where id = any($1)  (los enviados)
tx.commit().await?;
```

- **`for update skip locked`**, como en la expiración del capítulo 12: si hay dos réplicas del servicio, cada una toma filas distintas en lugar de esperar a la otra.
- **`order by seq`.** La migración [`0004_events.sql`](../../migrations/0004_events.sql#L3-L5 "alter table outbox") añade una columna `seq` autoincremental. `created_at` no basta: `now()` en PostgreSQL es la hora de **inicio** de la transacción, así que todos los eventos de una transacción comparten la misma.
- **Se para en el primer fallo.** Lo publicado hasta ahí se marca y el resto espera a la siguiente pasada. Si siguiera adelante, un evento posterior adelantaría a uno anterior.
- **Al menos una vez.** Si el proceso muere después de publicar y antes del `commit`, esos eventos siguen pendientes y se publicarán otra vez. Por eso los consumidores tienen que ser idempotentes.

[`relay`](../../crates/events/src/outbox.rs#L169-L211 "pub async fn relay") repite la pasada cada 250 ms con el esquema de siempre (`interval`, `select!`, `CancellationToken`). Si una pasada llena el lote, vuelve enseguida en lugar de esperar al siguiente tic: hay más pendientes. [`connect_optional`](../../crates/events/src/bus.rs#L117-L134 "pub async fn connect_optional") conecta si hay `NATS_URL`, y [`spawn_relay`](../../crates/events/src/bus.rs#L136-L148 "pub fn spawn_relay") arranca el *relay*. Sin ella, los eventos esperan en la tabla, lo cual es inofensivo: un *relay* arrancado más tarde los publica todos. El `main` de [`booking`](../../services/booking/src/main.rs#L60-L174 "async fn main()") y el de `catalog` cancelan el *token* al apagarse y **esperan** a que el *relay* termine su pasada.

> [!IMPORTANT]
> **Futuros que tienen que ser `Send`.** [`Publisher::publish`](../../crates/events/src/outbox.rs#L73-L80 "pub trait Publisher") devuelve `impl Future<Output = ...> + Send`. El *relay* corre en `tokio::spawn` sobre un *runtime* multihilo: entre un `.await` y el siguiente, la tarea puede continuar en **otro hilo**. Así que todo lo que el futuro guarda a través de un `.await` tiene que poder cambiar de hilo. Si una implementación mantuviera un `std::sync::MutexGuard` vivo mientras espera, su futuro no sería `Send` y **no compilaría**. Por eso el bus falso de los tests suelta el candado antes de devolver el futuro. En Java no existe esta comprobación: un `CompletableFuture` continúa en el hilo que toque, y si llevaba un candado de `synchronized` lo descubres en producción.

## NATS JetStream

NATS a secas reparte mensajes a quien esté escuchando en ese momento, y si nadie escucha se pierden. **JetStream** añade almacenamiento. [`bus.rs`](../../crates/events/src/bus.rs) contiene las tres piezas:

1. **Un *stream*.** [`ensure_stream`](../../crates/events/src/bus.rs#L33-L50 "pub async fn ensure_stream") crea `TAQUILLA`, que guarda todo lo que se publique en `taquilla.>` (`>` significa «uno o más niveles»). Es idempotente: cada servicio lo llama al arrancar.
2. **Un publicador con deduplicación.** [`JetStreamPublisher`](../../crates/events/src/bus.rs#L94-L112 "impl Publisher for JetStreamPublisher") pone en la cabecera `Nats-Msg-Id` el `id` del evento. Si el *relay* republica un evento dentro de la ventana de 2 minutos (`duplicate_window`), JetStream lo guarda una sola vez. Reduce los duplicados, pero no los elimina: un evento republicado tres minutos después sí entra.
3. **Consumidores duraderos.** [`durable_consumer`](../../crates/events/src/bus.rs#L52-L78 "pub async fn durable_consumer") crea un consumidor *pull* con nombre. JetStream recuerda qué ha confirmado: si el servicio se cae y vuelve, sigue donde lo dejó. Es el equivalente de un *consumer group* de Kafka. Usa `create_consumer`, que crea el consumidor o actualiza su configuración: si una versión nueva del servicio escucha un tema más, el consumidor que ya existía lo adopta al arrancar.

La publicación tiene **dos `.await`**: el primero envía el mensaje y el segundo espera a que el *stream* confirme que lo ha guardado. Solo entonces el *relay* marca la fila.

```rust
self.js
    .send_publish(message.subject, publish)
    .await                                     // enviado
    .map_err(...)?
    .await                                     // guardado por JetStream
    .map_err(...)?;
```

## Consumidores idempotentes

Como la entrega es al menos una vez, el mismo evento puede llegar dos veces. Un consumidor implementa el *trait* [`Handler`](../../crates/events/src/consumer.rs#L21-L42 "pub trait Handler"), que recibe la transacción y el sobre, y [`process`](../../crates/events/src/consumer.rs#L64-L104 "pub async fn process") lo envuelve:

```rust
let mut tx = pool.begin().await?;
let first_time = sqlx::query!(
    "insert into processed_events (consumer, event_id) values ($1, $2)
     on conflict do nothing", consumer, envelope.id)
    .execute(&mut *tx).await?
    .rows_affected() == 1;
if !first_time {
    return Ok(Outcome::Duplicate);      // ya aplicado: no se hace nada
}
handler.handle(&mut tx, envelope).await.map_err(ProcessError::Handler)?;
tx.commit().await?;
Ok(Outcome::Applied)
```

```mermaid
flowchart TD
    msg(["Llega un evento con id E"]) --> begin["begin"]
    begin --> ins["insert into processed_events (consumer, E)<br/>on conflict do nothing"]
    ins --> seen{"¿Se insertó la fila?"}
    seen -->|"No: ya se procesó"| dup["Duplicado: no se hace nada<br/>ack"]
    seen -->|"Sí: es nuevo"| handle["handler: aplica el efecto<br/>en la misma transacción"]
    handle --> ok{"¿Salió bien?"}
    ok -->|"Sí"| commit["commit<br/>ack"]
    ok -->|"No"| rollback["rollback: se borra también la marca<br/>nak: se reintentará"]
```

- **El identificador y el efecto van en la misma transacción.** Si el *handler* falla, se deshace todo, también la marca de «procesado», y la siguiente entrega lo intentará de nuevo.
- **Se recuerda el `id`, no el estado.** Comprobar `if status == pending` parece suficiente, pero falla cuando los eventos llegan desordenados o cuando dos eventos distintos llevan al mismo estado.
- **Cada consumidor tiene su registro.** La clave primaria es `(consumer, event_id)`: `tickets` y `notifications` procesan el mismo evento una vez cada uno.
- **`HandlerError = Box<dyn Error + Send + Sync>`.** Cada *handler* falla a su manera, y al consumidor solo le interesa anotarlo y reintentar. Es el uso razonable de un error en caja: en una frontera donde nadie va a hacer `match` sobre él.

## Reintentos y cartas muertas

[`run`](../../crates/events/src/consumer.rs#L170-L215 "pub async fn run") es el bucle del consumidor. Por cada mensaje decide entre tres respuestas a JetStream:

| Respuesta | Cuándo | Qué hace JetStream |
|-----------|--------|--------------------|
| `ack` | Procesado o duplicado | Lo da por terminado |
| `nak` con espera | Falló la base o el *handler*: puede funcionar más tarde | Lo vuelve a entregar tras la espera |
| `term` | Mensaje ilegible, o demasiados intentos | No lo entrega nunca más |

Antes del `term`, el mensaje se copia al tema `taquilla.dlq.<consumidor>`, la **cola de cartas muertas**, con dos cabeceras: el motivo y el tema original. Ahí espera a que alguien lo revise.

```mermaid
flowchart TD
    msg(["Mensaje entregado"]) --> parse{"¿Se puede leer?<br/>JSON válido, tipo conocido"}
    parse -->|"No"| dlq["Copia a taquilla.dlq.consumidor<br/>term"]
    parse -->|"Sí"| run{"¿process tuvo éxito?"}
    run -->|"Sí, o era un duplicado"| ack["ack"]
    run -->|"No"| tries{"¿Es ya la quinta entrega?"}
    tries -->|"No"| nak["nak con espera creciente<br/>500 ms, 1 s, 2 s ..."]
    tries -->|"Sí"| dlq
    nak -. "JetStream lo vuelve a entregar" .-> msg
```

El bucle distingue dos clases de fallo con un `enum` privado, [`Failure`](../../crates/events/src/consumer.rs#L329-L335 "enum Failure"): `Unprocessable` (JSON roto o tipo desconocido: reintentar no lo arregla, va directo a la DLQ) y `Retryable`. Para los segundos, la decisión es una función pura, [`RetryPolicy::verdict`](../../crates/events/src/consumer.rs#L139-L167 "pub fn verdict"): espera exponencial desde 500 ms (500 ms, 1 s, 2 s…) con tope de 30 s, y cartas muertas al quinto intento. Al ser pura se prueba sin bus ni base, en su propio ejemplo de documentación.

Un mensaje que siempre falla **no bloquea** a los demás: mientras espera su reentrega, el consumidor sigue con los siguientes. El precio es el orden: el mensaje reintentado llegará después de otros posteriores.

Por defecto el consumidor aplica los eventos de uno en uno. Un *handler* que espera a algo lento puede pedir más con [`Handler::concurrency`](../../crates/events/src/consumer.rs#L31-L41 "fn concurrency(&self) -> usize"): `run` usa `for_each_concurrent`, que avanza varios mensajes desde **la misma tarea** (concurrencia sin paralelismo: no lanza tareas, a diferencia del `JoinSet` del capítulo 09), y por eso los futuros pueden tomar prestados el *pool* y el *handler* sin `Arc`. Quien lo sube renuncia al orden entre eventos, también entre los de una misma reserva. `payments` lo usa en el capítulo 15.

### Orden

| Garantía | Quién la necesita | Cómo se consigue |
|----------|-------------------|------------------|
| Orden global | Casi nadie; es cara | Un solo consumidor sin reintentos fuera de orden |
| Orden por clave (por reserva) | Un consumidor que sigue el ciclo de vida de una reserva | En Kafka, la clave de partición; en JetStream, un tema por clave o consumidores que toleren desorden |
| Sin orden | Quien solo cuenta o notifica | Idempotencia y nada más |

Taquilla publica en orden (el *relay* se para en el primer fallo), pero los consumidores **no deben depender de ello**: los reintentos lo alteran. La saga del capítulo 15 tendrá que tolerar, por ejemplo, un `PaymentConfirmed` que llegue después de un `BookingExpired`.

## Tests

- **Ida y vuelta JSON**, con un evento antiguo y uno desconocido: [`event.rs`](../../crates/events/src/event.rs#L233-L327 "mod tests"), sin infraestructura.
- **Outbox y *relay* contra PostgreSQL** en [`tests/outbox.rs`](../../crates/events/tests/outbox.rs): [una transacción deshecha no deja evento](../../crates/events/tests/outbox.rs#L41-L52 "async fn a_rolled_back_transaction_leaves_no_event"); y [con el bus caído los eventos se acumulan, y al volver se publican en orden](../../crates/events/tests/outbox.rs#L91-L119 "async fn the_relay_keeps_events_while_the_bus_is_down_and_publishes_them_in_order"), con un [bus falso](../../crates/events/tests/outbox.rs#L54-L60 "struct FakeBus") que acepta N mensajes y luego falla.
- **Idempotencia:** [el mismo evento dos veces aplica el efecto una vez](../../crates/events/tests/outbox.rs#L154-L171 "async fn a_duplicate_event_is_applied_once_per_consumer"), y [un *handler* que falla no deja rastro](../../crates/events/tests/outbox.rs#L173-L191 "async fn a_failed_handler_records_nothing_so_the_retry_runs_it_again"). El efecto de prueba es real: el *handler* escribe otro evento en el outbox, y un `rollback` lo tiene que deshacer.
- **De punta a punta con NATS** en [`tests/nats.rs`](../../crates/events/tests/nats.rs#L66-L158 "async fn events_travel_once_and_bad_ones_end_in_the_dead_letter_queue"): outbox → *relay* → JetStream → consumidor. Comprueba que un evento republicado se deduplica, que un mensaje ilegible y uno que siempre falla acaban en la DLQ con su motivo, y que los tres buenos se aplican una vez cada uno aunque el venenoso vaya el primero.
- **`booking` escribe sus eventos** en [`tests/events.rs`](../../services/booking/tests/events.rs#L34-L89 "async fn each_booking_change_writes_its_event"), con la correlación incluida, y [una cancelación rechazada no escribe nada](../../services/booking/tests/events.rs#L91-L107 "async fn a_rejected_cancellation_writes_no_event").

## Así evolucionó

- `BookingRequest` lleva `correlation_id`, que el servidor gRPC copia de los metadatos de la llamada al evento.
- `BookingStore::cancel` recibe la hora y la correlación, para fecharlas en el evento.
- `release_expired` abre una transacción y la CTE devuelve también los identificadores de las reservas caducadas.
- `PgRepository::publish` del catálogo escribe `ShowPublished`.
- `docker-compose.yml` tiene un servicio `nats` con JetStream, y el CI lo arranca en el trabajo `database`.

> **Así evolucionó.** En el [capítulo 15](15-saga-servicios.md), `DomainEvent` gana `BookingPaid`, `RefundRequested` y `PaymentRefunded`, y `BookingCancelled` un campo opcional `reason`: justo la regla de evolución de este capítulo. El arranque del bus se separa en `connect_optional`, `spawn_relay` y `spawn_consumer`, porque los servicios nuevos consumen además de publicar.

> **Así evolucionó.** En la versión 1.2.0 `ShowPublished` lleva las sesiones y `booking` lo consume para llenar su inventario (ver la [página de arquitectura](arquitectura.md)). Al añadir ese tema apareció un fallo silencioso: `durable_consumer` usaba `get_or_create_consumer`, que devuelve el consumidor existente **sin aplicar la configuración nueva**, así que el consumidor `booking` de una instalación anterior habría seguido escuchando solo sus tres temas, sin error. Ahora usa `create_consumer`, que crea o actualiza.

## Pruébalo tú

```bash
git switch feature/m14-events
docker compose up -d postgres nats
export DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla
export NATS_URL=nats://localhost:4222
cargo test -p taquilla-events -- --include-ignored
cargo run -p taquilla-catalog &
cargo run -p taquilla-booking &
env -u NATS_URL cargo run -p taquilla-gateway &
curl -i -X POST localhost:8080/bookings -H 'content-type: application/json' \
     -H 'idempotency-key: evento-1' -H 'x-correlation-id: mi-traza' \
     -d '{"session_id": "9c3d2b7a-0000-4000-8000-000000000001", "quantity": 2}'
curl -s 'localhost:8222/jsz?streams=true'          # mensajes guardados en TAQUILLA
docker compose exec postgres psql -U taquilla -c \
  "select seq, subject, published_at is not null as sent, payload->>'correlation_id' from outbox order by seq desc limit 5"
```

Experimentos:

1. Para NATS (`docker compose stop nats`), haz tres reservas y mira el outbox. Arráncalo otra vez. ¿En qué orden salen?
2. Mueve la llamada a `announce` de `reserve` para que vaya **después** del `commit`. ¿Qué test lo detecta? ¿Qué pasaría si el proceso muriera entre las dos líneas?
3. Cambia `RetryPolicy::max_deliveries` a 1 en el test de NATS. ¿Qué motivo aparece en la DLQ para el mensaje venenoso?
4. Añade una variante `RefundIssued` a `DomainEvent` y compila. ¿Qué te pide el compilador?
5. Sustituye `order by seq` por `order by created_at` y publica tres eventos en la misma transacción. ¿Es estable el orden?

## Comprueba lo que sabes

```quiz
? ¿Qué problema resuelve el outbox que no resuelve «guardar y luego publicar»?
- [ ] Que el bus sea más rápido
- [x] Que el proceso muera o el bus falle entre las dos operaciones y el cambio quede sin anunciar
- [ ] Que los consumidores reciban los eventos en orden
> El evento se guarda en la misma transacción que el cambio: existen los dos o ninguno. Publicar es un paso posterior que se puede repetir.

? ¿Por qué la entrega es «al menos una vez» y no «exactamente una vez»?
- [ ] Porque NATS pierde mensajes
- [x] Porque el relay puede morir después de publicar y antes de marcar la fila, y la volverá a publicar
- [ ] Porque `skip locked` duplica filas
> Exactamente una vez requeriría una transacción entre PostgreSQL y NATS, que no existe. Se compensa con consumidores idempotentes.

? Un mensaje llega con un JSON que no se puede leer. ¿Qué hace el consumidor?
- [ ] `nak` para reintentarlo más tarde
- [ ] `ack` y lo olvida
- [x] Lo copia a la cola de cartas muertas y responde `term`
> Reintentar no arregla un JSON roto. Ignorarlo en silencio esconde el problema. La DLQ lo guarda para revisarlo.

? ¿Por qué el consumidor guarda el id del evento en lugar de comprobar el estado actual?
- [ ] Porque es más rápido
- [x] Porque con eventos repetidos o desordenados el estado no dice si este evento concreto ya se aplicó
- [ ] Porque PostgreSQL no permite leer el estado
> Dos eventos distintos pueden llevar al mismo estado, y uno antiguo puede llegar tarde. El id identifica la entrega, no el resultado.
```

## Autoevaluación

- [ ] Explico qué problema resuelve el *outbox* que no resuelve «guardar y luego publicar».
- [ ] Sé por qué la entrega es *al menos una vez* y no *exactamente una vez*, y cómo se compensa.
- [ ] Diferencio orden global, orden por clave y ausencia de orden, y sé qué necesita cada consumidor.
- [ ] Sé cuándo conviene `ack`, `nak` o `term`.
- [ ] Puedo añadir un evento nuevo tocando solo el `enum` y los consumidores interesados.
- [ ] Sé por qué un futuro que cruza un `tokio::spawn` tiene que ser `Send`.

## Trampas habituales

- Publicar en el bus dentro de la transacción de base de datos «para ir más rápido»: rompe la atomicidad.
- Idempotencia basada en el estado actual (`if status == X`) sin guardar el identificador del evento.
- Eventos que son una foto de toda la entidad: acoplan a los consumidores con tu modelo interno.
- Esquemas sin versión: el primer cambio rompe a todos.
- Ordenar el outbox por `created_at`: dentro de una transacción todas las filas tienen la misma hora.
- Reintentar para siempre un mensaje venenoso: bloquea o satura al consumidor. Ponle un límite y una DLQ.
- Mantener un `std::sync::MutexGuard` a través de un `.await`.

## Para profundizar

- [`async-nats`](https://docs.rs/async-nats) y [NATS by Example](https://natsbyexample.com): *streams*, consumidores *pull*, `ack`, `nak`, `term`.
- [JetStream: deduplicación de mensajes](https://docs.nats.io/using-nats/developer/develop_jetstream/model_deep_dive#message-deduplication).
- [Transactional Outbox](https://microservices.io/patterns/data/transactional-outbox.html) e [Idempotent Consumer](https://microservices.io/patterns/communication-style/idempotent-consumer.html).
- [serde: representación de enums](https://serde.rs/enum-representations.html).
- Alternativa con Kafka: [`rust-rdkafka`](https://github.com/fede1024/rust-rdkafka).

---

Anterior: [13 · gRPC con Tonic](13-grpc-tonic.md) · [Índice](README.md) · Siguiente: [15 · Saga y servicios consumidores](15-saga-servicios.md)
