# Arquitectura de Taquilla

Anexo de referencia. Muestra el sistema completo tal como queda al final del curso: qué componentes hay, qué hace cada uno y cómo se comunican entre sí. Cada pieza enlaza al capítulo donde se construye. El detalle de la venta paso a paso, con sus compensaciones, está en [La saga de venta paso a paso](saga.md).

## ¿Microservicios o monolito?

**Microservicios, en un monorepo.** Taquilla son seis programas independientes. Cada uno se compila a su propio binario, se empaqueta en su propia imagen Docker, arranca en su propio proceso y se puede desplegar, reiniciar o escalar sin tocar los demás. Entre ellos solo hablan **por la red**: REST, gRPC y eventos en NATS. Ningún servicio llama a una función de otro.

Lo que puede confundir es que todo vive en un único repositorio, que es un [workspace de Cargo](01-entorno-cargo.md). Los servicios comparten **código**, no **ejecución**: las bibliotecas de `crates/` se compilan *dentro* de cada binario que las usa, igual que dos microservicios Java pueden depender del mismo `.jar` de dominio sin dejar de ser servicios distintos.

| | Se comparte | No se comparte |
|-|-------------|----------------|
| Código | Bibliotecas de `crates/`: dominio, contratos gRPC, eventos y arranque común | La lógica de cada servicio, en `services/<nombre>` |
| Ejecución | Nada | Proceso, memoria, hilos, imagen Docker y puerto |
| Contratos | `.proto` de gRPC y el formato de los eventos | — |
| Datos | Un único servidor PostgreSQL, para simplificar el curso | Cada servicio tiene sus propias tablas y ninguno escribe en las de otro |
| Despliegue | Un `docker-compose.yml` para levantarlo todo | Cada servicio arranca, falla y se reinicia por separado |

> [!NOTE]
> **Por qué un monorepo.** Un cambio de contrato (un campo nuevo en un evento o en el `.proto`) se hace en un solo commit y el compilador comprueba a la vez al productor y a todos los consumidores. Con un repositorio por servicio, esa comprobación llegaría tarde, en ejecución. El coste es que todos los servicios usan las mismas versiones de dependencias, algo que en un curso es una ventaja.

## Mapa de componentes

```mermaid
flowchart TB
    client([Cliente web o móvil])
    door([Control de acceso])

    subgraph publicos [Servicios con API pública]
        catalog[catalog<br/>REST :3000]
        gateway[gateway<br/>REST + SSE :8080]
        tickets[tickets<br/>REST :3002]
    end

    subgraph internos [Servicios internos]
        booking[booking<br/>gRPC :50051]
        payments[payments]
        notifications[notifications]
    end

    nats[[NATS JetStream<br/>stream TAQUILLA]]
    pg[(PostgreSQL :5432<br/>tablas de cada servicio)]

    client -- "REST: catálogo" --> catalog
    client -- "REST + SSE: reservas" --> gateway
    client -- "REST: entradas y QR" --> tickets
    door -- "REST: validar QR" --> tickets
    gateway -- "gRPC" --> booking

    catalog -. "publica" .-> nats
    booking <-. "publica y consume" .-> nats
    payments <-. "publica y consume" .-> nats
    tickets <-. "publica y consume" .-> nats
    nats -. "consume" .-> notifications

    publicos --- pg
    internos --- pg
```

Las flechas continuas son llamadas **síncronas**: quien llama espera la respuesta. Las discontinuas son **asíncronas**: el emisor publica un evento y sigue con lo suyo, sin saber quién lo leerá ni cuándo. Todos los servicios salvo el `gateway` guardan sus datos en PostgreSQL, y los seis envían métricas a Prometheus y trazas a Jaeger (ver [Observabilidad](#observabilidad)).

## Los componentes

| Componente | Qué hace | Entrada | Publica | Consume | Tablas | Capítulo |
|------------|----------|---------|---------|---------|--------|----------|
| [`catalog`](../../services/catalog/src/main.rs#L1-L12 "//! Catalog service") | Espectáculos y sesiones: alta, listado, búsqueda y detalle | REST `:3000` | `ShowPublished` | — | `shows`, `sessions` | 10, 11 |
| [`gateway`](../../services/gateway/src/main.rs#L1-L7 "//! Public REST gateway") | Única puerta pública para reservar: traduce REST a gRPC y la disponibilidad a SSE | REST + SSE `:8080` | — | — | ninguna | 13 |
| [`booking`](../../services/booking/src/main.rs#L1-L10 "//! Booking service") | Reserva plazas sin sobreventa, expira las reservas pendientes y orquesta su ciclo de vida | gRPC `:50051` | `SeatsReserved`, `BookingPaid`, `BookingExpired`, `BookingCancelled`, `RefundRequested` | `ShowPublished`, `PaymentConfirmed`, `PaymentRejected`, `TicketIssued` | `inventory`, `bookings` | 12, 13, 15 |
| [`payments`](../../services/payments/src/main.rs#L1-L8 "//! Payments service") | Cobra y reembolsa una vez por reserva | solo eventos | `PaymentConfirmed`, `PaymentRejected`, `PaymentRefunded` | `SeatsReserved`, `RefundRequested`, `BookingCancelled` | `charges` | 09, 15 |
| [`tickets`](../../services/tickets/src/main.rs#L1-L9 "//! Tickets service") | Emite entradas con QR firmado y las valida en la puerta, una sola vez | REST `:3002` y eventos | `TicketIssued` | `BookingPaid` | `tickets` | 15 |
| [`notifications`](../../services/notifications/src/main.rs#L1-L8 "//! Notifications service") | Registra el aviso que recibiría el comprador | solo eventos | — | `TicketIssued`, `BookingCancelled`, `BookingExpired`, `PaymentRefunded` | `notifications` | 15 |
| PostgreSQL 17 | Datos de todos los servicios, `outbox` y `processed_events` | `:5432` | | | | 11, 14 |
| NATS JetStream | Bus de eventos persistente: stream `TAQUILLA` con los subjects `taquilla.>` | `:4222` | | | | 14 |
| Prometheus | Lee `/metrics` de cada servicio cada 5 segundos | `:9090` | | | | 16 |
| Jaeger | Recibe y muestra las trazas OTLP | `:16686` | | | | 16 |

Y las bibliotecas que comparten:

| Crate | Qué aporta | Lo usan |
|-------|------------|---------|
| [`taquilla-domain`](../../crates/domain/src/lib.rs#L1-L17 "//! Taquilla domain") | Tipos y reglas de negocio puras, sin I/O: `Money`, `Show`, `Booking`, precios, búsqueda | todos |
| [`taquilla-proto`](../../crates/proto/proto/booking.proto#L11-L21 "service Booking") | Contrato gRPC de `booking`, generado desde el `.proto` en compilación | `booking`, `gateway` |
| [`taquilla-events`](../../crates/events/src/lib.rs#L1-L8 "//! Domain events") | Eventos de dominio, `outbox`, *relay* a NATS y consumidores idempotentes con DLQ | todos salvo `gateway` |
| [`taquilla-service`](../../crates/service/src/lib.rs#L1-L11 "//! What every Taquilla service shares") | Arranque común: configuración, logs, trazas, métricas y `/health`, `/ready`, `/metrics` | los seis servicios |
| `taquilla-basics` | Ejemplos del [capítulo 00](00-fundamentos.md); no lo usa ningún servicio | — |

## Comunicación síncrona: REST y gRPC

| De | A | Protocolo | Operaciones |
|----|---|-----------|-------------|
| Cliente | `catalog` | REST/JSON | [`GET /shows`, `POST /shows`, `GET /shows/{id}`, `GET /shows/{id}/sessions`](../../services/catalog/src/api.rs#L30-L41 "pub fn router") |
| Cliente | `gateway` | REST/JSON y SSE | [`POST /bookings`, `GET /bookings/{id}`, `DELETE /bookings/{id}`, `GET /sessions/{id}/availability`](../../services/gateway/src/api.rs#L44-L76 "pub fn app(state: AppState) -> Router") |
| `gateway` | `booking` | gRPC (HTTP/2 + Protocol Buffers) | [`ReserveTickets`, `GetBooking`, `CancelBooking`, `WatchAvailability` (*streaming*)](../../crates/proto/proto/booking.proto#L11-L21 "service Booking") |
| Cliente | `tickets` | REST | [`GET /bookings/{id}/tickets`, `GET /tickets/{id}/qr.svg`](../../services/tickets/src/api.rs#L46-L54 "pub fn app(state: AppState) -> Router") |
| Control de acceso | `tickets` | REST | `POST /tickets/validate`: una entrada solo entra una vez |

- **Por qué un `gateway`.** El exterior habla REST y JSON, que entiende cualquier navegador. Dentro, `gateway` y `booking` hablan gRPC: contrato tipado, binario y con *streaming*. El `gateway` pone un plazo (*deadline*) a cada llamada y propaga el `x-correlation-id`. La disponibilidad en directo llega a `booking` como un *stream* gRPC y sale al navegador como *Server-Sent Events*.
- **`catalog` y `tickets` no pasan por el `gateway`** en esta versión: son lecturas sencillas por REST. En producción, un balanceador o un *API gateway* de infraestructura los pondría detrás de la misma entrada.
- **`payments` y `notifications` no tienen API de negocio.** Solo reaccionan a eventos. Exponen únicamente su puerto de administración (`:9092` y `:9093`) con `/health`, `/ready` y `/metrics`. `booking` expone el suyo en `:9091`.

## Comunicación asíncrona: eventos en NATS JetStream

Cada evento es un [`DomainEvent`](../../crates/events/src/event.rs#L47-L144 "pub enum DomainEvent") dentro de un sobre (`Envelope`) con su id, la fecha y el `correlation_id` de la petición que lo causó. El subject indica qué servicio lo produce: [`taquilla.<servicio>.<evento>`](../../crates/events/src/event.rs#L214-L230 "pub const fn subject").

| Evento | Subject | Lo publica | Lo consumen |
|--------|---------|------------|-------------|
| `ShowPublished` | `taquilla.catalog.show_published` | `catalog` | `booking`, que da de alta las sesiones en su inventario |
| `SeatsReserved` | `taquilla.booking.seats_reserved` | `booking` | `payments` |
| `PaymentConfirmed` | `taquilla.payments.payment_confirmed` | `payments` | `booking` |
| `PaymentRejected` | `taquilla.payments.payment_rejected` | `payments` | `booking` |
| `BookingPaid` | `taquilla.booking.booking_paid` | `booking` | `tickets` |
| `TicketIssued` | `taquilla.tickets.ticket_issued` | `tickets` | `booking`, `notifications` |
| `BookingExpired` | `taquilla.booking.booking_expired` | `booking` | `notifications` |
| `BookingCancelled` | `taquilla.booking.booking_cancelled` | `booking` | `payments`, `notifications` |
| `RefundRequested` | `taquilla.booking.refund_requested` | `booking` | `payments` |
| `PaymentRefunded` | `taquilla.payments.payment_refunded` | `payments` | `notifications` |

### Cómo viaja un evento: outbox, relay y consumidor idempotente

Publicar un evento y guardar el cambio que lo provoca tienen que ser **una sola operación**. Si se guardara la reserva y el proceso muriera antes de publicar, `payments` nunca se enteraría. Taquilla usa el patrón *transactional outbox* del [capítulo 14](14-eventos-bus-outbox.md):

```mermaid
sequenceDiagram
    participant S as Servicio emisor
    participant DB as PostgreSQL
    participant R as Relay (tarea del emisor)
    participant N as NATS JetStream
    participant C as Servicio consumidor
    S->>DB: BEGIN · cambio de negocio + fila en outbox · COMMIT
    loop cada 250 ms
        R->>DB: filas de outbox sin publicar, en orden
        R->>N: publish con Nats-Msg-Id = id del evento
        N-->>R: ack (guardado en el stream)
        R->>DB: published_at = now()
    end
    N->>C: entrega (consumidor durable)
    C->>DB: BEGIN · ¿ya en processed_events? · efecto + su propia fila en outbox · COMMIT
    C-->>N: ack
```

1. El servicio escribe el cambio y el evento en la tabla `outbox` en la **misma transacción** ([`outbox::enqueue`](../../crates/events/src/outbox.rs#L21-L53 "pub async fn enqueue")).
2. Una tarea en segundo plano del propio servicio, el [*relay*](../../crates/events/src/outbox.rs#L166-L208 "pub async fn relay"), publica las filas pendientes en NATS cada 250 ms y las marca como publicadas. JetStream descarta duplicados con el mismo id durante dos minutos.
3. Cada consumidor es **durable**: si está caído, los eventos lo esperan en el stream. La entrega es *al menos una vez*, así que cada consumidor anota en `processed_events` los ids que ya aplicó y descarta los repetidos ([`consumer`](../../crates/events/src/consumer.rs#L1 "//! Idempotent")).
4. Un evento que falla cinco veces va a la cola de mensajes muertos, `taquilla.dlq.<consumidor>`, para revisarlo sin bloquear a los siguientes.

## La venta de principio a fin

```mermaid
sequenceDiagram
    actor U as Comprador
    participant G as gateway
    participant B as booking
    participant P as payments
    participant T as tickets
    participant N as notifications
    U->>G: POST /bookings (REST)
    G->>B: ReserveTickets (gRPC)
    B->>B: resta plazas y crea la reserva pending
    B-->>G: reserva pending
    G-->>U: 201 Created
    B--)P: SeatsReserved
    P->>P: cobra una sola vez
    P--)B: PaymentConfirmed
    B->>B: pending → paid
    B--)T: BookingPaid
    T->>T: emite entradas con QR firmado
    T--)B: TicketIssued
    T--)N: TicketIssued
    B->>B: paid → issued
    N->>N: «tus entradas están listas»
    U->>T: GET /bookings/{id}/tickets
```

La parte síncrona termina en cuanto la reserva queda `pending`: el comprador recibe la respuesta enseguida y el resto ocurre por eventos. Es una **saga coreografiada**: no hay un orquestador central, cada servicio reacciona a los eventos de los demás. Los caminos alternativos (pago rechazado, pago que llega tarde a una reserva caducada, cancelación de una reserva pagada) están dibujados en [La saga de venta paso a paso](saga.md).

## La base de datos compartida

Todos los servicios usan el mismo PostgreSQL y las mismas [migraciones](../../migrations), para que el curso se levante con un solo contenedor. Cada servicio solo escribe en sus tablas:

| Tablas | Dueño |
|--------|-------|
| `shows`, `sessions` | `catalog` |
| `inventory`, `bookings` | `booking` |
| `charges` | `payments` |
| `tickets` | `tickets` |
| `notifications` | `notifications` |
| `outbox`, `processed_events` | todos: cada servicio escribe sus eventos y su progreso como consumidor |

Ninguna consulta de un servicio une sus tablas con las de otro. Por eso pasar a una base de datos por servicio solo cambiaría la cadena de conexión de cada uno.

### Cómo sabe `booking` qué vender

El catálogo es el dueño de los espectáculos y sus sesiones; `booking` es el dueño de las plazas vendidas. Para vender, `booking` necesita de cada sesión el aforo, el precio base y el tipo de espectáculo (para la política de precio). No los lee de las tablas del catálogo ni se los pide en cada reserva: le llegan **dentro del evento** `ShowPublished`, que lleva una [`PublishedSession`](../../crates/events/src/event.rs#L146-L160 "pub struct PublishedSession") por sesión, y [`inventory::stock`](../../services/booking/src/inventory.rs#L15-L59 "pub async fn stock") las guarda en su tabla `inventory`.

```mermaid
sequenceDiagram
    actor O as Organizador
    participant C as catalog
    participant N as NATS JetStream
    participant B as booking
    O->>C: POST /shows (REST)
    C->>C: shows + sessions + outbox, en una transacción
    C--)N: ShowPublished (aforo, precio y tipo de cada sesión)
    N--)B: entrega al consumidor booking
    B->>B: insert into inventory, on conflict do nothing
    Note over B: desde aquí la sesión se puede reservar
```

- **Transferencia de estado en el evento.** El evento lleva lo que el consumidor necesita, no todo el espectáculo. Así `booking` vende aunque el catálogo esté caído, y el catálogo no recibe una llamada por cada compra en plena apertura de venta.
- **Idempotente.** Si el evento llega dos veces, `on conflict do nothing` deja la fila como estaba y no reinicia las ventas.
- **Consistencia eventual.** Entre que el catálogo guarda la sesión y `booking` recibe el evento pasan milisegundos; en ese hueco, reservar devuelve `SessionNotFound`. Es el precio de no compartir tablas, y en este caso es asumible.
- **El catálogo no necesita las ventas.** Su campo `available` es el aforo publicado; la disponibilidad en directo la da `booking` por el SSE del `gateway`. Si algún día el catálogo quisiera mostrar «quedan pocas», consumiría los eventos de `booking` y guardaría su propia copia, en el mismo sentido inverso.

> [!NOTE]
> **Así evolucionó.** Hasta la versión 1.2.0, `booking` actualizaba la columna `sessions.sold` del catálogo: dos servicios compartían un dato que cambia en cada venta. La migración [`0006_booking_inventory.sql`](../../migrations/0006_booking_inventory.sql#L8-L20 "create table inventory") creó `inventory`, copió en ella las ventas existentes y quitó `sold` de `sessions`. Las estrategias de bloqueo del [capítulo 12](12-concurrencia-reservas.md) no cambiaron: ahora bloquean la fila de `inventory`.

## Observabilidad

- **Correlación.** El `gateway` acepta o genera un `x-correlation-id`, lo envía a `booking` como metadato gRPC y `booking` lo guarda en cada evento. Los consumidores lo ponen en su *span*, así que un mismo id aparece en los logs de los cinco servicios que intervienen en una compra.
- **Trazas.** Cada servicio exporta sus *spans* por OTLP a Jaeger cuando hay `OTEL_EXPORTER_OTLP_ENDPOINT`.
- **Métricas.** Prometheus lee `/metrics` de cada servicio: peticiones HTTP, reservas, eventos procesados por consumidor y resultado, eventos pendientes en `outbox`, validaciones en la puerta.
- **Sondas.** `/health` dice si el proceso vive; `/ready`, si puede trabajar (base de datos y NATS accesibles). Docker usa `--health` dentro del propio binario.

Todo esto se construye en el [capítulo 16](16-observabilidad-produccion.md).

## Puertos

| Servicio | Puerto | Qué sirve |
|----------|--------|-----------|
| `catalog` | 3000 | API REST, `/health`, `/ready`, `/metrics` |
| `gateway` | 8080 | API REST + SSE, `/health`, `/ready`, `/metrics` |
| `booking` | 50051 / 9091 | gRPC / administración |
| `payments` | 9092 | administración |
| `tickets` | 3002 | API REST, `/health`, `/ready`, `/metrics` |
| `notifications` | 9093 | administración |
| PostgreSQL | 5432 | base de datos |
| NATS | 4222 / 8222 | clientes / monitorización |
| Prometheus | 9090 | interfaz web |
| Jaeger | 16686 | interfaz web |

Para levantarlo todo:

```bash
docker compose up -d --build   # 6 servicios + PostgreSQL, NATS, Prometheus y Jaeger
docker compose ps              # todos healthy
```

La definición completa está en [`docker-compose.yml`](../../docker-compose.yml).

## Qué cambiaría en producción

| En el curso | En producción |
|-------------|---------------|
| Un PostgreSQL para todos, con tablas separadas por dueño | Una base de datos por servicio: basta con dar a cada uno su propia `DATABASE_URL` y repartir las migraciones |
| `catalog` y `tickets` expuestos directamente | Todo detrás de un balanceador o *API gateway* con TLS, autenticación y límites de peticiones |
| Pasarela de pago simulada en `payments` | Integración real, con sus propios reintentos e idempotencia |
| `notifications` solo registra el aviso | Envío real de correo o *push* |
| Un nodo de NATS | Clúster de JetStream con réplicas |
| Claves de firma de QR en una variable de entorno | Gestor de secretos con rotación (el formato `TICKETS_KEYS` ya admite varias claves) |
