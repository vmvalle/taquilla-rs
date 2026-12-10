# 2 · Arrancar los servicios

<!-- course: summary="Qué hace cada uno de los seis servicios, en qué puerto escucha, qué variables necesita, cómo arrancarlos uno a uno o todos con Docker Compose, y cómo comprar una entrada de punta a punta." -->

Taquilla son seis servicios pequeños. Esta guía explica cómo arrancar cada uno por separado con `cargo run`, cómo levantarlos todos con Docker Compose y cómo comprobar que funcionan comprando una entrada de punta a punta.

Requisito: haber completado la [puesta en marcha](01-puesta-en-marcha.md) (PostgreSQL y NATS en marcha, migraciones aplicadas, proyecto compilado).

## El sistema de un vistazo

```mermaid
flowchart LR
    client(["Cliente<br/>curl, navegador"])
    subgraph publico ["HTTP público"]
        catalog["catalog :3000<br/>REST: espectáculos"]
        gateway["gateway :8080<br/>REST + SSE: reservas"]
        tickets["tickets :3002<br/>REST: entradas y puerta"]
    end
    subgraph interno ["Interno"]
        booking["booking :50051<br/>gRPC: reservas"]
        payments["payments<br/>cobra"]
        notifications["notifications<br/>avisa"]
    end
    nats[("NATS JetStream :4222")]
    pg[("PostgreSQL :5432")]
    client --> catalog
    client --> gateway
    client --> tickets
    gateway -->|gRPC| booking
    catalog -. eventos .-> nats
    booking <-. eventos .-> nats
    payments <-. eventos .-> nats
    tickets <-. eventos .-> nats
    nats -. eventos .-> notifications
    catalog --> pg
    booking --> pg
    payments --> pg
    tickets --> pg
    notifications --> pg
```

La explicación de por qué está partido así está en el anexo de [arquitectura](../curso/arquitectura.md). Aquí interesa lo práctico:

| Servicio | Paquete de Cargo | Puerto | Protocolo | Salud y métricas | Necesita |
|----------|------------------|--------|-----------|------------------|----------|
| `catalog` | `taquilla-catalog` | 3000 | REST | `:3000/health`, `/ready`, `/metrics` | Nada (en memoria); PostgreSQL y NATS opcionales |
| `booking` | `taquilla-booking` | 50051 | gRPC | `:9091/health`, `/ready`, `/metrics` | PostgreSQL; NATS opcional |
| `gateway` | `taquilla-gateway` | 8080 | REST + SSE | `:8080/health`, `/ready`, `/metrics` | `booking` |
| `payments` | `taquilla-payments` | ninguno de negocio | Solo eventos | `:9092/health`, `/ready`, `/metrics` | PostgreSQL y NATS |
| `tickets` | `taquilla-tickets` | 3002 | REST | `:3002/health`, `/ready`, `/metrics` | PostgreSQL, NATS y `TICKETS_KEYS` |
| `notifications` | `taquilla-notifications` | ninguno de negocio | Solo eventos | `:9093/health`, `/ready`, `/metrics` | PostgreSQL y NATS |

## Antes de arrancar nada

En **cada terminal** donde vayas a lanzar un servicio:

```bash
cd taquilla-rs
set -a; source .env; set +a      # exporta DATABASE_URL, NATS_URL y TICKETS_KEYS
docker compose ps                # postgres y nats deben estar (healthy)
```

Un servicio al que le falta una variable obligatoria no arranca, y lo dice:

```text
Error: missing environment variable DATABASE_URL
```

## Servicio a servicio

Cada servicio va en su terminal (o usa el [guion de más abajo](#los-seis-a-la-vez-en-un-terminal) para lanzarlos todos). El orden recomendado es el de esta sección, aunque casi ninguno depende de que otro esté ya arriba: los eventos esperan en NATS a quien llegue tarde.

### catalog

```bash
cargo run -p taquilla-catalog
```

```text
INFO taquilla_catalog: catalog starting config=Config { catalog_addr: "0.0.0.0:3000", catalog_seed: "data/seed.json", database_url: Some("***"), nats_url: Some("nats://localhost:4222") }
INFO async_nats::connector: connected successfully server=4222 max_payload=1048576
```

Fíjate en `database_url: Some("***")`: la configuración se imprime al arrancar, pero los secretos salen tapados.

| Modo | Cómo | Qué pasa |
|------|------|----------|
| En memoria | Sin `DATABASE_URL` en el entorno | Carga [`data/seed.json`](../../data/seed.json) en un `HashMap`. Nada persiste. Ideal para los capítulos 10 y anteriores |
| PostgreSQL | Con `DATABASE_URL` | Aplica las migraciones pendientes y, si la tabla `shows` está vacía, la siembra con el mismo JSON |
| Con eventos | Además, `NATS_URL` | Publica `ShowPublished` por cada espectáculo: así se entera `booking` de qué se puede vender |

Pruébalo:

```bash
curl -s localhost:3000/shows | jq '.items | length'
curl -s 'localhost:3000/shows?city=madrid&kind=concert' | jq '.items[].title'
curl -s 'localhost:3000/shows?q=jazz+city:Madrid' | jq '.items[].title'
curl -s localhost:3000/shows/5b0f6a1e-0000-4000-8000-000000000002/sessions | jq
```

| Ruta | Qué devuelve |
|------|--------------|
| `GET /shows` | Listado paginado. Filtros `city`, `kind`, `q` (sintaxis de búsqueda), `page`, `size` |
| `GET /shows/{id}` | Un espectáculo |
| `GET /shows/{id}/sessions` | Sus sesiones, con aforo y precio |
| `POST /shows` | Publica un espectáculo con sus sesiones |

### booking

```bash
cargo run -p taquilla-booking
```

Es gRPC: no se le puede hablar con `curl`. Con [`grpcurl`](https://github.com/fullstorydev/grpcurl), y gracias a que el servicio expone *reflection*, no hace falta ni el fichero `.proto`:

```bash
grpcurl -plaintext localhost:50051 list
grpcurl -plaintext localhost:50051 describe taquilla.booking.v1.Booking
curl -s localhost:9091/ready        # su servidor de administración sí es HTTP
```

```text
grpc.reflection.v1.ServerReflection
taquilla.booking.v1.Booking
```

| Variable | Efecto |
|----------|--------|
| `BOOKING_STRATEGY=atomic` (por defecto), `pessimistic` u `optimistic` | La estrategia contra la sobreventa del capítulo 12 |
| `NATS_URL` | Sin ella, `booking` reserva igual, pero sus eventos se quedan en la tabla `outbox` y la saga no avanza |

`booking` no lee las tablas del catálogo: tiene su propia tabla `inventory`, que se rellena con los eventos `ShowPublished`. Por eso **una sesión solo se puede reservar si `catalog` la publicó con NATS conectado** y `booking` ha procesado el evento.

### gateway

```bash
cargo run -p taquilla-gateway
```

La única puerta pública para reservar. No toca la base: traduce REST a gRPC y llama a `booking` en `BOOKING_URL` (por defecto `http://127.0.0.1:50051`).

| Ruta | Qué hace |
|------|----------|
| `POST /bookings` | Reserva. Cabecera `idempotency-key` **obligatoria**; `x-correlation-id` opcional |
| `GET /bookings/{id}` | Estado de la reserva |
| `DELETE /bookings/{id}` | Cancela una reserva pendiente o pagada |
| `GET /sessions/{id}/availability` | *Server-Sent Events*: las plazas libres ahora, y cada cambio |

### payments, tickets y notifications

```bash
cargo run -p taquilla-payments
cargo run -p taquilla-tickets
cargo run -p taquilla-notifications
```

Los tres consumen eventos. `payments` cobra con una pasarela **simulada y determinista** ([`gateway.rs`](../../services/payments/src/gateway.rs)): tarda entre 50 y 400 ms según el id de la reserva y **rechaza una de cada diez**, lo que permite ver la compensación de la saga sin provocar nada.

| Servicio | Variables propias | Rutas de negocio |
|----------|-------------------|------------------|
| `payments` | `PAYMENTS_TIMEOUT_MS` (2000), `PAYMENTS_CONCURRENCY` (8 cobros a la vez) | Ninguna |
| `tickets` | `TICKETS_KEYS` (obligatoria), `TICKETS_ADDR` | `GET /bookings/{id}/tickets`, `GET /tickets/{id}/qr.svg`, `POST /tickets/validate` |
| `notifications` | Ninguna | Ninguna: escribe el aviso en su log y en la tabla `notifications` |

### Los seis a la vez, en un terminal

Para no abrir seis terminales, este guion los lanza en segundo plano con un log por servicio:

```bash
set -a; source .env; set +a
cargo build --workspace
mkdir -p /tmp/taquilla
for s in catalog booking gateway payments tickets notifications; do
  target/debug/taquilla-$s > /tmp/taquilla/$s.log 2>&1 &
  echo $! > /tmp/taquilla/$s.pid
done

for p in 3000 9091 8080 9092 3002 9093; do
  echo "$p health=$(curl -s localhost:$p/health) ready=$(curl -s localhost:$p/ready)"
done
```

```text
3000 health=ok ready=ready
9091 health=ok ready=ready
8080 health=ok ready=ready
9092 health=ok ready=ready
3002 health=ok ready=ready
9093 health=ok ready=ready
```

Para seguir los logs, `tail -f /tmp/taquilla/*.log`. Para pararlos (reciben `SIGTERM` y hacen un apagado ordenado):

```bash
for s in catalog booking gateway payments tickets notifications; do kill "$(cat /tmp/taquilla/$s.pid)"; done
```

## Comprar una entrada de punta a punta

Con los seis servicios arriba, esta es la vida de una compra:

```mermaid
sequenceDiagram
    participant C as Cliente
    participant G as gateway
    participant B as booking
    participant P as payments
    participant T as tickets
    participant N as notifications
    C->>G: POST /bookings
    G->>B: ReserveTickets (gRPC)
    B-->>G: reserva pending
    G-->>C: 201 Created
    B-)P: SeatsReserved
    P-)B: PaymentConfirmed
    Note over B: pending → paid
    B-)T: BookingPaid
    T-)B: TicketIssued
    Note over B: paid → issued
    T-)N: TicketIssued
    Note over N: «Tus 2 entradas están listas»
```

**1. Elige una sesión.**

```bash
curl -s localhost:3000/shows/5b0f6a1e-0000-4000-8000-000000000002/sessions | jq '.[0]'
SESSION=9c3d2b7a-0000-4000-8000-000000000002
```

**2. Reserva dos entradas.** La respuesta llega con la reserva `pending`: el cobro ocurre después, de forma asíncrona.

```bash
curl -s -i -X POST localhost:8080/bookings \
  -H 'content-type: application/json' \
  -H 'idempotency-key: guia-demo-1' \
  -H 'x-correlation-id: guia-demo-0001' \
  -d "{\"session_id\": \"$SESSION\", \"quantity\": 2}"
```

```text
HTTP/1.1 201 Created
content-type: application/json
location: /bookings/688d93b6-d1c7-4ee1-b4ea-3e11380df0cd
x-correlation-id: guia-demo-0001

{"id":"688d93b6-d1c7-4ee1-b4ea-3e11380df0cd","session_id":"9c3d2b7a-0000-4000-8000-000000000002","quantity":2,"state":"pending","total_cents":9000,"expires_at":"2026-12-10T17:17:26Z"}
```

Repite **exactamente** la misma petición: responde `200` (no `201`) con la **misma** reserva. Eso es la idempotencia: un reintento del cliente no compra dos veces.

**3. Mira cómo termina.** Un segundo después, la saga ha cobrado y emitido:

```bash
BOOKING=688d93b6-d1c7-4ee1-b4ea-3e11380df0cd     # el id de tu respuesta
curl -s localhost:8080/bookings/$BOOKING | jq .state
```

```text
"issued"
```

| Estado | Significa |
|--------|-----------|
| `pending` | Plazas retenidas 10 minutos, a la espera del cobro |
| `paid` | Cobrada; `tickets` está emitiendo |
| `issued` | Entradas emitidas: fin feliz |
| `cancelled` | Cobro rechazado, cancelada por el cliente, o emisión imposible (con reembolso) |
| `expired` | Nadie pagó a tiempo; las plazas vuelven a la venta |

Si te sale `cancelled`, te ha tocado una de las reservas que la pasarela simulada rechaza: repite con otra `idempotency-key`.

**4. Recoge las entradas y pasa por la puerta.**

```bash
curl -s localhost:3002/bookings/$BOOKING/tickets | jq
CODE=$(curl -s localhost:3002/bookings/$BOOKING/tickets | jq -r '.[0].code')
TICKET=$(curl -s localhost:3002/bookings/$BOOKING/tickets | jq -r '.[0].id')
curl -s -o entrada.svg localhost:3002/tickets/$TICKET/qr.svg        # el QR, para abrir en el navegador

curl -s -X POST localhost:3002/tickets/validate -H 'content-type: application/json' -d "{\"code\": \"$CODE\"}"
curl -s -X POST localhost:3002/tickets/validate -H 'content-type: application/json' -d "{\"code\": \"$CODE\"}"
```

```text
{"ticket_id":"9885a17e-4b02-4a74-843d-2f780fd8d713","booking_id":"688d93b6-…","session_id":"9c3d2b7a-…"}
{"error":"ticket already used"}
```

La primera validación deja pasar; la segunda responde `409`: una entrada solo entra una vez.

**5. Sigue la compra por los logs.** El `x-correlation-id` que enviaste aparece en los cinco servicios:

```bash
for s in gateway booking payments tickets notifications; do
  echo "$s: $(grep -c guia-demo-0001 /tmp/taquilla/$s.log)"
done
```

```text
gateway: 1
booking: 3
payments: 1
tickets: 2
notifications: 2
```

**6. Mira la disponibilidad en directo.** En un terminal, deja abierto el flujo SSE; en otro, reserva. Cada reserva empuja una línea nueva:

```bash
curl -sN localhost:8080/sessions/$SESSION/availability
```

```text
event: availability
data: {"available":14998,"capacity":15000,"session_id":"9c3d2b7a-0000-4000-8000-000000000002"}
```

> [!NOTE]
> La disponibilidad **en vivo** la da el `gateway` (que pregunta a `booking`). El campo `available` de `GET /shows/{id}/sessions` del catálogo es el aforo publicado: desde la versión 1.2.0 el catálogo no conoce las ventas, que pertenecen a `booking`.

## Todo con un comando (Docker Compose)

```bash
docker compose up -d --build
docker compose ps
```

La primera vez construye las imágenes (compila todo en `release` dentro de Docker, así que tarda bastantes minutos; ocupa alrededor de 1 GB). Después arranca diez contenedores:

```text
NAME                          STATUS                    PORTS
taquilla-rs-booking-1         Up 25 seconds (healthy)   0.0.0.0:9091->9091/tcp, 0.0.0.0:50051->50051/tcp
taquilla-rs-catalog-1         Up 25 seconds (healthy)   0.0.0.0:3000->3000/tcp
taquilla-rs-gateway-1         Up 20 seconds (healthy)   0.0.0.0:8080->8080/tcp
taquilla-rs-jaeger-1          Up 26 seconds             0.0.0.0:16686->16686/tcp
taquilla-rs-nats-1            Up 19 minutes (healthy)   0.0.0.0:4222->4222/tcp, 0.0.0.0:8222->8222/tcp
taquilla-rs-notifications-1   Up 25 seconds (healthy)   0.0.0.0:9093->9093/tcp
taquilla-rs-payments-1        Up 25 seconds (healthy)   0.0.0.0:9092->9092/tcp
taquilla-rs-postgres-1        Up 19 minutes (healthy)   0.0.0.0:5432->5432/tcp
taquilla-rs-prometheus-1      Up 26 seconds             0.0.0.0:9090->9090/tcp
taquilla-rs-tickets-1         Up 25 seconds (healthy)   0.0.0.0:3002->3002/tcp
```

Los puertos son los mismos que en nativo, así que **todos los `curl` de esta guía funcionan igual**. Lo que cambia:

| | Nativo | Compose |
|-|--------|---------|
| Logs | Texto, en el terminal o en el fichero que elijas | JSON: `docker compose logs -f gateway` |
| Trazas | Apagadas (salvo que exportes `OTEL_EXPORTER_OTLP_ENDPOINT`) | Enviadas a Jaeger: <http://localhost:16686> |
| Métricas | Cada servicio las expone en `/metrics`, pero nadie las recoge | Prometheus las lee cada 5 s: <http://localhost:9090> |
| Configuración | Tu shell | El bloque `environment` de [`docker-compose.yml`](../../docker-compose.yml) |

Operaciones habituales:

```bash
docker compose logs -f booking payments          # seguir los logs de dos servicios
docker compose logs --no-log-prefix gateway | jq -r 'select(.span.correlation_id == "guia-demo-0001") | .fields.message'
docker compose restart payments                  # reiniciar uno
docker compose stop payments                     # pararlo: los eventos le esperan en NATS
docker compose up -d --build booking             # reconstruir solo uno tras cambiar su código
docker compose down                              # parar todo; los datos se conservan
docker compose down -v                           # parar todo y BORRAR los datos (PostgreSQL y NATS)
```

> [!WARNING]
> No mezcles los dos modos a la vez: si `docker compose up -d` tiene `catalog` en el puerto 3000, `cargo run -p taquilla-catalog` falla con `Address already in use`. Para trabajar en nativo deja en Docker solo la infraestructura: `docker compose up -d postgres nats` (y `docker compose stop catalog booking gateway payments tickets notifications` si venías del modo completo).

## Ejemplos ejecutables

Además de los servicios, el repositorio trae programas pequeños que ilustran capítulos concretos:

| Comando | Qué muestra | Necesita |
|---------|-------------|----------|
| `cargo run -p taquilla-basics --example tour` | La sintaxis del capítulo 00 | Nada |
| `cargo run -p taquilla-payments --example charge_queue` | La cola de cobros con apagado ordenado (capítulo 09). Prueba Ctrl+C | Nada |
| `cargo run -p taquilla-payments --example blocking_runtime` | Qué pasa al bloquear un hilo del *runtime* (capítulo 09) | Nada |
| `cargo run --release -p taquilla-booking --example strategies` | Compara las tres estrategias de reserva y escribe la tabla de [`estrategias-reserva.md`](../curso/estrategias-reserva.md) | PostgreSQL y `DATABASE_URL` |
| `cargo run --profile profiling -p taquilla-catalog --example profile` | El catálogo con un perfilador de CPU dentro ([guía 5](05-monitorizacion.md#perfilar-la-cpu-flamegraph)) | La base `bench` |

## Siguiente paso

- [Ejecutar las pruebas](03-pruebas.md).
- [Simular una apertura de venta](04-pruebas-de-carga.md).
