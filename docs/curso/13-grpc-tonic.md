# 13 · gRPC con Tonic

<!-- course: phase="D · Sistema distribuido" hours="12-14" summary="Contratos con Protocol Buffers, servidor y cliente gRPC con Tonic, streaming de disponibilidad, errores de dominio como códigos gRPC y un gateway REST con SSE como única puerta pública." -->

**Rama:** `feature/m13-grpc` · **OpenSpec:** [`m13-grpc`](../../openspec/changes/archive/2026-12-10-m13-grpc/proposal.md) · **Plan original:** [módulo 13](../plan/13-grpc-tonic.md)

## Qué vas a aprender

- Definir un contrato con Protocol Buffers y hacerlo evolucionar sin romper a los clientes.
- Generar el código en la compilación con `build.rs`.
- Implementar un servidor gRPC con Tonic y llamarlo desde un cliente real.
- Enviar un *stream* de mensajes desde el servidor con un canal de difusión.
- Traducir errores de dominio a códigos gRPC, y estos a HTTP, sin filtrar detalles internos.
- Entender la **regla del huérfano** (*orphan rule*), que decide quién puede implementar qué *trait*.
- Poner un *gateway* REST delante, con plazos por llamada, identificador de correlación y *Server-Sent Events*.

## Puente desde Java

| Java | Rust |
|------|------|
| `protoc` + plugin `grpc-java` (Maven) | `tonic-prost-build` desde `build.rs` |
| `BookingGrpc.BookingImplBase` | *Trait* generado `booking_server::Booking` que implementas |
| `StreamObserver<T>` | `Stream<Item = Result<T, Status>>` |
| `ServerInterceptor` | Capas de `tower` (`TraceLayer`) o interceptores de Tonic |
| `Status.NOT_FOUND.withDescription(..)` | `Status::not_found(..)` |
| `withDeadlineAfter(2, SECONDS)` | `request.set_timeout(Duration::from_secs(2))` |
| `grpc-services` (health) | `tonic-health` |
| `ProtoReflectionService` | `tonic-reflection` |
| Spring Cloud Gateway | Un servicio Axum propio que traduce a gRPC |

## Qué es gRPC y por qué aquí

**gRPC** es una forma de que un programa llame a una función de otro programa por la red. En lugar de diseñar URLs y documentos JSON, se escribe un **contrato** en un fichero `.proto` con los métodos del servicio y los mensajes que intercambian. A partir de ese fichero, una herramienta genera el código del cliente y el esqueleto del servidor en cada lenguaje. Llamar al servicio remoto se parece a llamar a un método: `client.reserve_tickets(request).await`.

| | REST + JSON | gRPC |
|-|-------------|------|
| Contrato | Convenciones y, si acaso, un documento OpenAPI | El fichero `.proto`, obligatorio; de él sale el código |
| Formato de los datos | JSON: texto, legible, con los nombres de los campos | Protocol Buffers: binario, compacto, con números de campo |
| Transporte | HTTP/1.1 o HTTP/2 | Siempre HTTP/2 |
| Operaciones | Verbos sobre recursos: `GET /bookings/{id}` | Métodos: `GetBooking(GetBookingRequest)` |
| *Streaming* | Hay que añadirlo aparte (SSE, WebSocket) | Incluido: del servidor, del cliente o en ambos sentidos |
| Errores | Códigos HTTP | Un conjunto fijo de códigos: `NOT_FOUND`, `UNAVAILABLE`... |
| Lo entiende un navegador | Sí | No directamente |
| Uso habitual | APIs públicas | Comunicación interna entre servicios |

Taquilla usa los dos: REST hacia fuera, porque lo entiende cualquier cliente, y gRPC entre el `gateway` y `booking`, donde interesan el contrato estricto y el *streaming*.

```mermaid
flowchart LR
    browser(["Navegador o app"]) -->|"REST + JSON<br/>POST /bookings"| gateway["gateway<br/>Axum"]
    gateway -->|"gRPC: ReserveTickets<br/>HTTP/2 + Protocol Buffers"| booking["booking<br/>Tonic"]
    booking --> pg[("PostgreSQL")]
    booking -. "stream gRPC:<br/>WatchAvailability" .-> gateway
    gateway -. "Server-Sent Events" .-> browser
```

Las tecnologías que aparecen en el capítulo:

| Nombre | Qué es | En Java |
|--------|--------|---------|
| Protocol Buffers (*protobuf*) | El lenguaje del contrato (`.proto`) y el formato binario de los mensajes | Lo mismo |
| `protoc` | El compilador de `.proto`; un programa externo que hay que instalar | Lo mismo |
| `prost` | Crate que representa los mensajes protobuf como `struct` de Rust | Las clases generadas por `protobuf-java` |
| **Tonic** | La implementación de gRPC en Rust: servidor y cliente sobre Tokio, Hyper y Tower | `grpc-java` |
| HTTP/2 | Versión de HTTP con muchas peticiones simultáneas por una sola conexión (multiplexación) y cabeceras binarias | Lo mismo |
| *Server-Sent Events* (SSE) | Una respuesta HTTP que no termina: el servidor va escribiendo eventos y el navegador los lee con `EventSource` | `SseEmitter` de Spring |
| *Gateway* | Un servicio que recibe las peticiones de fuera y las traduce a llamadas internas | Spring Cloud Gateway, un BFF |

gRPC tiene cuatro tipos de llamada, según quién envíe uno o varios mensajes:

| Tipo | Petición | Respuesta | En Taquilla |
|------|----------|-----------|-------------|
| Unaria | Un mensaje | Un mensaje | `ReserveTickets`, `GetBooking`, `CancelBooking`, `ConfirmPayment` |
| *Streaming* del servidor | Un mensaje | Muchos | `WatchAvailability` |
| *Streaming* del cliente | Muchos | Un mensaje | No se usa |
| Bidireccional | Muchos | Muchos | No se usa |

Y dos conceptos de Rust que este capítulo necesita:

- **`Stream`**. Es a un iterador lo que un future es a un valor: una secuencia de elementos que van llegando **con el tiempo**. Un iterador tiene `next()`; un *stream*, `next().await`. Es el tipo natural para «las plazas libres, y después cada cambio».
- **`Pin<Box<dyn Stream<...> + Send>>`**. Se lee de dentro afuera: «algún tipo que es un `Stream`» (`dyn Stream`), «guardado en el montón» (`Box`), «que no se moverá de sitio en memoria» (`Pin`) y «que puede cambiar de hilo» (`Send`). `Pin` hace falta porque los futures y *streams* generados por el compilador pueden guardar referencias a sí mismos, y moverlos las dejaría apuntando al sitio anterior. En la práctica es una fórmula que se escribe igual siempre que hay que dar nombre a un future o a un *stream* cuyo tipo real no se puede escribir.

## El contrato

[`booking.proto`](../../crates/proto/proto/booking.proto#L11-L21 "service Booking") describe el servicio interno de reservas:

```proto
package taquilla.booking.v1;

service Booking {
  rpc ReserveTickets(ReserveTicketsRequest) returns (BookingReply);
  rpc GetBooking(GetBookingRequest) returns (BookingReply);
  rpc CancelBooking(CancelBookingRequest) returns (BookingReply);
  rpc ConfirmPayment(ConfirmPaymentRequest) returns (BookingReply);
  rpc WatchAvailability(WatchAvailabilityRequest) returns (stream Availability);
}
```

Cada campo tiene un **número**, y eso es lo que viaja por la red, no el nombre. De ahí salen las reglas de evolución:

- **Nunca reutilices ni renumeres un campo.** Un cliente antiguo interpretaría el número con el significado viejo.
- **Añade campos nuevos con números nuevos.** Un cliente antiguo los ignora; uno nuevo que no los recibe ve el valor por defecto (`0`, `""`, `false`).
- **El `0` de un `enum` significa «sin especificar»** (`BOOKING_STATE_UNSPECIFIED`). Es lo que lee quien recibe un valor que no conoce.
- **La versión va en el paquete** (`v1`). Un cambio incompatible sería `taquilla.booking.v2`, servido junto a `v1` mientras los clientes migran.

## Generar el código en la compilación

El crate [`taquilla-proto`](../../crates/proto/src/lib.rs#L8-L24 "pub mod booking") contiene el `.proto` y un [`build.rs`](../../crates/proto/build.rs#L7-L16 "fn main") que Cargo ejecuta **antes** de compilar el crate:

```rust
tonic_prost_build::configure()
    .file_descriptor_set_path(out_dir.join("taquilla_descriptor.bin"))
    .compile_protos(&["proto/booking.proto"], &["proto"])?;
println!("cargo:rerun-if-changed=proto");
```

Un `build.rs` es un programa Rust normal que Cargo compila y ejecuta **antes** de compilar el crate al que pertenece. Sirve para generar código o preparar algo que la compilación necesita. Es el papel que en Maven hace un plugin en la fase `generate-sources`.

```mermaid
flowchart LR
    proto["booking.proto<br/>el contrato"] --> build["build.rs<br/>tonic-prost-build"]
    build -->|"llama a"| protoc["protoc"]
    protoc --> gen["Código Rust generado<br/>en target/ (OUT_DIR)"]
    gen --> msgs["Mensajes<br/>struct ReserveTicketsRequest ..."]
    gen --> client["Cliente<br/>BookingClient"]
    gen --> server["Trait del servidor<br/>Booking"]
    client -->|"lo usa"| gw["gateway"]
    server -->|"lo implementa"| bk["booking"]
```

El código generado se escribe en `OUT_DIR` (dentro de `target/`, nunca en el repositorio), y `tonic::include_proto!` lo pega en un módulo. Contiene un `struct` por mensaje, un `enum` por enumeración, un cliente (`BookingClient`) y un *trait* para el servidor (`Booking`). La línea `rerun-if-changed` hace que `build.rs` solo se repita cuando cambia el contrato, no en cada compilación.

> [!WARNING]
> `tonic-prost-build` necesita el compilador `protoc` instalado: `apt install protobuf-compiler` o `brew install protobuf`. En CI se instala en cada trabajo que compila el *workspace*. Desde Tonic 0.14, la integración con `prost` vive en crates propios (`tonic-prost` y `tonic-prost-build`).

El código generado no sigue las *lints* del *workspace* (le faltan documentación e implementaciones de `Debug`), así que su módulo las relaja con un `#[allow(..., reason = "generated by tonic-prost-build")]`. El resto del crate sigue igual de estricto.

## El servidor

[`BookingService`](../../services/booking/src/grpc.rs#L22-L28 "pub struct BookingService") implementa el *trait* generado sobre el `BookingStore` del capítulo 12. Así es [`reserve_tickets`](../../services/booking/src/grpc.rs#L64-L89 "async fn reserve_tickets"):

```rust
#[tonic::async_trait]
impl Booking for BookingService {
    async fn reserve_tickets(&self, request: Request<ReserveTicketsRequest>)
        -> Result<Response<BookingReply>, Status>
    {
        let request = request.into_inner();
        let booking = BookingRequest {
            session: parse_id(&request.session_id, "session_id")?,
            quantity: request.quantity,
            idempotency_key: request.idempotency_key,
        };
        let reservation = self.store.reserve(&booking, self.clock.now()).await.map_err(status)?;
        self.announce(&reservation);
        Ok(Response::new(reply(&reservation)))
    }
}
```

- **`#[tonic::async_trait]`.** El *trait* generado devuelve futuros en caja (`Pin<Box<dyn Future + Send>>`), para que el servidor pueda guardar el servicio como objeto *trait*. Es la tercera salida que vimos en el capítulo 11 para `async fn` en *traits*: aquí la eligió el generador de código.
- **Los mensajes son tipos de transporte**, como los DTO del capítulo 10. Los identificadores llegan como texto y [`parse_id`](../../services/booking/src/grpc.rs#L211-L215 "fn parse_id") los convierte en `SessionId` o `BookingId`. Si el texto no es un UUID, la respuesta es `INVALID_ARGUMENT`.
- **El resto ya existía.** Las reglas, la transacción y la idempotencia son del capítulo 12. La capa gRPC solo traduce.

Para servir las cuatro llamadas, el almacén ganó [`get`](../../services/booking/src/store.rs#L305-L330 "pub async fn get"), [`cancel`](../../services/booking/src/store.rs#L332-L349 "pub async fn cancel") y [`confirm_payment`](../../services/booking/src/store.rs#L351-L372 "pub async fn confirm_payment"). Los dos últimos bloquean la fila de la reserva (`for update`), para que un pago y una cancelación de la misma reserva no se crucen, y preguntan al dominio si la transición está permitida con [`BookingStatus::check_transition`](../../crates/domain/src/booking.rs#L144-L159 "pub const fn check_transition"). La tabla de transiciones del capítulo 03 sigue en un solo sitio, aunque el estado viva ahora en PostgreSQL.

## Errores: dominio → gRPC → HTTP

[`status`](../../services/booking/src/grpc.rs#L158-L185 "pub fn status") traduce cada `BookingError` a un código gRPC, y [`http_status`](../../services/gateway/src/error.rs#L21-L43 "pub const fn http_status") del *gateway* traduce cada código a HTTP:

| `BookingError` | gRPC | HTTP en el *gateway* |
|----------------|------|----------------------|
| `SessionNotFound`, `BookingNotFound` | `NOT_FOUND` | 404 |
| `InvalidQuantity` (y un id que no es UUID) | `INVALID_ARGUMENT` | 422 |
| `InsufficientCapacity` | `RESOURCE_EXHAUSTED` | 409 |
| `InvalidTransition` | `FAILED_PRECONDITION` | 409 |
| `Storage` | `UNAVAILABLE` | 503 |
| `NoPricingPolicy`, `AmountOverflow` | `INTERNAL` | 500, sin detalles |

`Storage` se traduce a `UNAVAILABLE` y no a `INTERNAL`, como proponía el plan. Es un fallo transitorio (la base no responde o la sesión está demasiado disputada) y `UNAVAILABLE` le dice al cliente que **puede reintentar**. Usar `INTERNAL` como cajón de sastre es una de las trampas del módulo.

> [!IMPORTANT]
> **La regla del huérfano.** El plan escribe `impl From<ReservaError> for Status`, pero en Taquilla eso **no compila**: `BookingError` está en el crate del dominio y `Status` en Tonic, y ninguno de los dos es del crate `booking`. Rust solo deja implementar un *trait* en un crate si el *trait* o el tipo son de ese crate. Si no fuera así, dos crates podrían escribir implementaciones distintas del mismo par y nadie sabría cuál vale. En Java no existe el problema, porque una clase solo implementa interfaces en su propia declaración. Las salidas son una función (`status`, lo que hace Taquilla), un *newtype* local que envuelva el error, o implementar el *trait* en el crate dueño de uno de los tipos. En el *gateway*, `impl From<Status> for ApiError` sí compila: `ApiError` es suyo.

## *Streaming* de disponibilidad

`WatchAvailability` devuelve un *stream*: primero las plazas libres actuales y después cada cambio. El servidor publica los cambios en un [`AvailabilityFeed`](../../services/booking/src/feed.rs#L7-L16 "pub struct AvailabilityFeed"), un canal `tokio::sync::broadcast` en el que cada suscriptor recibe todos los mensajes. Publican la reserva, la cancelación y el [trabajo de expiración](../../services/booking/src/expiration.rs#L113-L149 "pub async fn expiration_loop").

[`watch_availability`](../../services/booking/src/grpc.rs#L130-L155 "async fn watch_availability") construye el *stream*:

```rust
let changes = BroadcastStream::new(self.feed.subscribe());       // 1. suscribirse
let current = self.store.availability(session).await.map_err(status)?; // 2. leer el estado

let updates = changes.filter_map(move |change| match change {
    Ok(availability) if availability.session == session => Some(Ok(message(availability))),
    Ok(_) => None,
    Err(BroadcastStreamRecvError::Lagged(missed)) => None,         // 3. un lento no frena a nadie
});
let stream = tokio_stream::once(Ok(message(current))).chain(updates);
```

1. **Suscribirse antes de leer.** Si leyera primero y se suscribiera después, un cambio ocurrido entre medias se perdería.
2. **Cada suscriptor tiene su propio búfer** (1.024 mensajes). Un cliente lento no frena a los demás: si se queda atrás, pierde los mensajes más antiguos y recibe `Lagged`. Para la disponibilidad basta, porque solo importa el último valor.
3. **Cancelación.** Si el cliente se desconecta o vence su plazo, Tonic suelta el *stream*, y con él el receptor del canal. No hay que hacer nada más: en Rust, liberar es soltar.

El tipo del *stream* es [`Pin<Box<dyn Stream<...> + Send>>`](../../services/booking/src/grpc.rs#L53-L56 "pub type AvailabilityStream"). El tipo real, una cadena de adaptadores, no se puede escribir a mano.

## Arranque: salud, reflexión y correlación

El [`main`](../../services/booking/src/main.rs#L60-L174 "async fn main()") del servicio registra tres servicios en el mismo puerto:

- **`tonic-health`**: el protocolo estándar `grpc.health.v1`, que entienden los balanceadores y `grpc_health_probe`. Además, [`taquilla-booking --health`](../../services/booking/src/main.rs#L176-L198 "async fn health_check") lo consulta y sale con código 0 o 1, lo que servirá como comprobación de salud del contenedor en el capítulo 16.
- **`tonic-reflection`**: publica el esquema, así que `grpcurl -plaintext localhost:50051 list` funciona sin tener el `.proto`.
- **`BookingServer`**: el servicio de reservas.

Los metadatos gRPC viajan como cabeceras HTTP/2. Por eso la misma `TraceLayer` de `tower-http` que usan los servicios REST, en su versión `new_for_grpc`, pone en el *span* el `x-correlation-id` que envía el *gateway*.

## El *gateway*

[`services/gateway`](../../services/gateway/src/lib.rs) es la única puerta pública. `booking` es un servicio interno: su contrato puede cambiar y no debe estar expuesto a Internet.

| Método | Ruta | gRPC |
|--------|------|------|
| POST | `/bookings` (cabecera `Idempotency-Key`) | `ReserveTickets`: `201` si es nueva, `200` si la clave ya se usó |
| GET | `/bookings/{id}` | `GetBooking` |
| DELETE | `/bookings/{id}` | `CancelBooking` |
| GET | `/sessions/{id}/availability` | `WatchAvailability`, como *Server-Sent Events* |

[`AppState`](../../services/gateway/src/api.rs#L34-L42 "pub struct AppState") guarda un `BookingClient<Channel>`. Clonarlo es barato: todos los clones comparten la misma conexión HTTP/2, que lleva muchas llamadas a la vez (multiplexación). Por eso cada *handler* hace `state.booking.clone()`. El [`main`](../../services/gateway/src/main.rs#L47-L91 "async fn main()") crea el canal con `connect_lazy`: el *gateway* arranca aunque `booking` aún no esté listo, y conecta, o reconecta, cuando hace falta.

Cada llamada pasa por [`grpc`](../../services/gateway/src/api.rs#L238-L254 "fn grpc<T>"):

```rust
fn grpc<T>(message: T, headers: &HeaderMap, deadline: Option<Duration>) -> tonic::Request<T> {
    let mut request = tonic::Request::new(message);
    if let Some(deadline) = deadline {
        request.set_timeout(deadline);              // viaja como cabecera grpc-timeout
    }
    // ... copia x-correlation-id a los metadatos
    request
}
```

- **Plazo de 2 segundos** en las llamadas unarias. Tonic lo envía como `grpc-timeout`, así que el servidor también lo conoce. Si vence, el cliente recibe `DEADLINE_EXCEEDED` (504) y el servidor deja de procesar la llamada en el siguiente `.await`, porque su futuro se suelta.
- **Correlación.** El identificador que generó o recibió el *gateway* llega a los logs de `booking`.
- **Sin plazo para el *stream*.** [`watch_availability`](../../services/gateway/src/api.rs#L198-L225 "async fn watch_availability") convierte cada mensaje gRPC en un evento SSE `availability`. Un navegador lo lee con `new EventSource(url)`. Cuando el navegador se va, Axum suelta el *stream*, y con él la llamada gRPC.

[`ApiError`](../../services/gateway/src/error.rs#L52-L73 "impl IntoResponse for ApiError") aplica la tabla de errores y, en los 5xx, responde solo con la frase estándar (`service unavailable`). El detalle queda en el log.

## Tests

- **Servidor real, cliente real.** [`tests/grpc.rs`](../../services/booking/tests/grpc.rs#L31-L51 "async fn start") arranca el servicio en `127.0.0.1:0`, para que el sistema operativo elija un puerto libre, y lo llama con el cliente generado. Cubre [los códigos de error](../../services/booking/tests/grpc.rs#L89-L112 "async fn domain_errors_become_status_codes"), [el ciclo de vida pagar-cancelar y el pago tardío](../../services/booking/tests/grpc.rs#L114-L172 "async fn pay_then_cancel_follows_the_life_cycle") y [el *stream* de disponibilidad](../../services/booking/tests/grpc.rs#L174-L211 "async fn watchers_see_every_change"). Necesita PostgreSQL, como los del capítulo 12.
- **El *gateway* contra un servicio falso.** [`tests/gateway.rs`](../../services/gateway/tests/gateway.rs#L29-L34 "struct FakeBooking") implementa el mismo *trait* generado con respuestas en memoria y lo sirve en un puerto efímero. Sin base de datos, comprueba la traducción completa HTTP → gRPC → HTTP: [aforo insuficiente da 409](../../services/gateway/tests/gateway.rs#L180-L189 "async fn sold_out_is_a_409"), [la correlación llega como metadato](../../services/gateway/tests/gateway.rs#L160-L170 "async fn a_new_booking_is_created"), [un 503 no da detalles](../../services/gateway/tests/gateway.rs#L227-L236 "async fn an_unavailable_service_is_a_503_without_details") y [la disponibilidad llega como SSE](../../services/gateway/tests/gateway.rs#L238-L260 "async fn availability_is_streamed_as_server_sent_events").

## Así evolucionó

- El dominio ganó `BookingError::BookingNotFound` y `BookingStatus::check_transition`, que ahora también usa `Booking` por dentro.
- `Reservation` lleva el estado (`state`) y, cuando una operación cambia el aforo, la disponibilidad resultante.
- `release_expired` devuelve también la disponibilidad de cada sesión que recuperó plazas, y `expiration_loop` la publica en el `AvailabilityFeed`.

> **Así evolucionó.** En el [capítulo 14](14-eventos-bus-outbox.md), `BookingRequest` gana `correlation_id`, que `reserve_tickets` copia de los metadatos gRPC, y `cancel` recibe la hora y la correlación. Ambos datos acaban en los eventos que el almacén escribe en el outbox.

## Pruébalo tú

```bash
git switch feature/m13-grpc
cargo test -p taquilla-gateway                 # sin base de datos
docker compose up -d postgres
export DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla
cargo test -p taquilla-booking -- --ignored
cargo run -p taquilla-catalog &                # crea las sesiones de la semilla
cargo run -p taquilla-booking &
cargo run -p taquilla-gateway &
curl -N localhost:8080/sessions/9c3d2b7a-0000-4000-8000-000000000001/availability &
curl -i -X POST localhost:8080/bookings -H 'content-type: application/json' \
     -H 'idempotency-key: mi-compra-1' \
     -d '{"session_id": "9c3d2b7a-0000-4000-8000-000000000001", "quantity": 2}'
grpcurl -plaintext localhost:50051 list
```

Experimentos:

1. Añade al `.proto` un campo `string zone = 4;` en `ReserveTicketsRequest`, recompila solo el servidor y llama con el cliente antiguo. ¿Qué recibe el servidor en `zone`?
2. Cambia el número de `quantity` a `5` y llama con un cliente compilado antes del cambio. ¿Qué cantidad llega?
3. Pon en el *gateway* un plazo de 1 ms y pide una reserva. ¿Qué código HTTP devuelve? ¿Llega a crearse la reserva?
4. Abre dos `curl -N` a la disponibilidad, para uno con Ctrl+Z (sin cerrarlo) y haz 2.000 reservas. ¿Qué ves en el log de `booking` cuando lo reanudas?
5. Intenta escribir `impl From<BookingError> for tonic::Status` en el crate `booking` y lee el error E0117.

## Comprueba lo que sabes

```quiz
? ¿Por qué gRPC usa HTTP/2?
- [ ] Porque HTTP/1.1 no admite cuerpos binarios
- [x] Por la multiplexación de muchas llamadas en una conexión y por los streams en ambos sentidos
- [ ] Porque HTTP/2 cifra siempre
> Un cliente gRPC mantiene una conexión y lanza cientos de llamadas concurrentes por ella. Los streams del servidor salen de ahí.

? Un cliente antiguo recibe un mensaje con un campo nuevo que no conoce. ¿Qué pasa?
- [x] Lo ignora y lee el resto con normalidad
- [ ] Falla al deserializar
- [ ] Lo interpreta como el campo anterior con ese nombre
> Proto3 ignora los números de campo desconocidos. Por eso nunca se reutiliza un número.

? ¿Por qué no compila `impl From<BookingError> for tonic::Status` en el crate `booking`?
- [ ] Porque `Status` no implementa `From`
- [x] Por la regla del huérfano: ni el trait ni el tipo pertenecen al crate
- [ ] Porque `BookingError` no es `Send`
> Una implementación debe vivir en el crate del trait o en el de uno de los tipos. Así nunca hay dos implementaciones en conflicto.

? ¿Qué código gRPC se usa cuando la base de datos no responde y el cliente puede reintentar?
- [ ] `INTERNAL`
- [x] `UNAVAILABLE`
- [ ] `ABORTED`
> `UNAVAILABLE` señala un fallo transitorio. `INTERNAL` indica un error que reintentar no arregla.

? En el stream de disponibilidad, ¿por qué el servidor se suscribe al canal antes de leer las plazas actuales?
- [ ] Porque `subscribe` es más rápido
- [x] Para no perder un cambio ocurrido entre la lectura y la suscripción
- [ ] Porque el canal exige un suscriptor para publicar
> Si un cambio llega dos veces no pasa nada, porque solo importa el último valor. Perder uno, en cambio, deja la pantalla desactualizada.
```

## Autoevaluación

- [ ] Explico por qué gRPC usa HTTP/2 y qué ventaja tiene frente a REST para el tráfico interno.
- [ ] Sé cambiar un contrato `.proto` sin romper a los clientes antiguos.
- [ ] Traduzco errores de dominio a códigos de estado sin filtrar detalles internos.
- [ ] Sé qué ocurre en el servidor cuando el cliente cancela la llamada o vence su plazo.
- [ ] Puedo depurar el servicio con `grpcurl` gracias a la reflexión.

## Trampas habituales

- Un `build.rs` sin `cargo:rerun-if-changed`, o compilar en CI sin `protoc`.
- `Status::internal` como cajón de sastre: el cliente pierde la información que necesita para decidir.
- *Streams* sin control de retraso: un consumidor lento no debe frenar a los demás.
- Exponer `booking` directamente a Internet: el contrato interno no es una API pública.
- Leer el estado y suscribirse después: se pierden los cambios ocurridos entre medias.
- Llamadas unarias sin plazo: un servicio colgado arrastra a todos los que lo llaman.

## Para profundizar

- [Tonic](https://github.com/hyperium/tonic): README y tutoriales *helloworld* y *routeguide*.
- [Protocol Buffers, proto3](https://protobuf.dev/programming-guides/proto3/): tipos, `oneof` y la sección *Updating A Message Type*.
- [Códigos de estado de gRPC](https://grpc.io/docs/guides/status-codes/) y [plazos](https://grpc.io/docs/guides/deadlines/).
- [`tokio::sync::broadcast`](https://docs.rs/tokio/latest/tokio/sync/broadcast/): semántica de `Lagged`.
- *The Rust Reference*, sección [*Orphan rules*](https://doc.rust-lang.org/reference/items/implementations.html#orphan-rules).

---

Anterior: [12 · Concurrencia y consistencia](12-concurrencia-reservas.md) · [Índice](README.md) · Siguiente: [14 · Eventos de dominio y bus de mensajes](14-eventos-bus-outbox.md)
