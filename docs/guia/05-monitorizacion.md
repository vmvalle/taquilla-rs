# 5 · Monitorización y rendimiento

<!-- course: summary="Dónde mirar para saber qué hace Taquilla: logs con correlation_id, métricas en Prometheus con sus consultas, trazas en Jaeger, colas en NATS, estadísticas de PostgreSQL, flamegraphs y micro-benchmarks." -->

Esta guía es el manual de instrumentos: qué señal emite el sistema, dónde se ve y cómo se interpreta. El [capítulo 16](../curso/16-observabilidad-produccion.md) explica cómo está construido por dentro; aquí se usa.

## Qué mirar según la pregunta

| Pregunta | Instrumento | Dónde |
|----------|-------------|-------|
| ¿Está vivo? ¿Puede atender? | Sondas `/health` y `/ready` | [Salud](#salud-de-los-servicios) |
| ¿Qué pasó con **esta** compra? | Logs filtrados por `correlation_id` | [Logs](#logs) |
| ¿Dónde se fue el tiempo de esta petición? | Trazas | [Jaeger](#trazas-con-jaeger) |
| ¿Cuántas reservas por segundo? ¿Qué latencia? ¿Cuántos errores? | Métricas | [Prometheus](#métricas-con-prometheus) |
| ¿Hay eventos atascados? | Cola de cada consumidor | [NATS](#el-bus-nats-jetstream) |
| ¿Cuadra lo vendido? ¿Qué hace la base? | SQL | [PostgreSQL](#la-base-postgresql) |
| ¿Cuánta CPU y memoria usa cada servicio? | `docker stats`, `top` | [Recursos](#cpu-y-memoria) |
| ¿En qué función se gasta la CPU? | *Flamegraph* | [Perfilar](#perfilar-la-cpu-flamegraph) |
| ¿Este cambio hace más rápida esta función? | Micro-benchmarks | [criterion](#micro-benchmarks-con-criterion) |

```mermaid
flowchart LR
    subgraph servicios ["Los seis servicios"]
        s["logs · /metrics · spans"]
    end
    s -->|"salida estándar"| logs["docker compose logs<br/>o tu terminal"]
    prom["Prometheus :9090"] -->|"lee /metrics cada 5 s"| s
    s -->|"OTLP gRPC :4317"| jaeger["Jaeger :16686"]
    nats["NATS :8222<br/>/jsz: colas y consumidores"]
    pg["PostgreSQL<br/>pg_stat_*, tablas de negocio"]
```

Para tener todos los instrumentos a la vez, usa el sistema completo:

```bash
docker compose up -d --build
```

| Interfaz | URL |
|----------|-----|
| Prometheus | <http://localhost:9090> |
| Jaeger | <http://localhost:16686> |
| Monitor de NATS | <http://localhost:8222> |

## Salud de los servicios

Cada servicio responde a dos preguntas distintas:

```bash
for p in 3000 9091 8080 9092 3002 9093; do
  echo "$p health=$(curl -s localhost:$p/health) ready=$(curl -s localhost:$p/ready)"
done
```

| Sonda | Pregunta | Responde |
|-------|----------|----------|
| `/health` | ¿El proceso está vivo? | `200 ok` siempre que pueda contestar |
| `/ready` | ¿Puede atender ahora? Comprueba PostgreSQL y NATS | `200 ready`, o `503 not ready: postgres` con la lista de lo que falla |

| Puerto | Servicio | | Puerto | Servicio |
|--------|----------|-|--------|----------|
| 3000 | `catalog` | | 9092 | `payments` |
| 9091 | `booking` | | 3002 | `tickets` |
| 8080 | `gateway` | | 9093 | `notifications` |

Pruébalo: `docker compose stop postgres`, repite el bucle (los `ready` pasan a `not ready: postgres`, los `health` siguen en `ok`) y `docker compose start postgres`.

En Docker, `docker compose ps` enseña la misma información en la columna `STATUS`: `(healthy)`, `(unhealthy)` o `(health: starting)`. La calcula el propio binario con `--health`, porque las imágenes no tienen `curl`.

## Logs

### Dónde están

| Modo | Dónde | Formato |
|------|-------|---------|
| `cargo run` | Tu terminal | Texto con colores |
| `docker compose` | `docker compose logs -f <servicio>` | JSON, una línea por evento |

### Cuánto detalle: `RUST_LOG`

```bash
RUST_LOG=debug cargo run -p taquilla-booking                         # todo en debug
RUST_LOG=info,taquilla_booking=debug cargo run -p taquilla-booking   # debug solo en nuestro código
RUST_LOG=info,sqlx=debug cargo run -p taquilla-catalog               # ver cada consulta SQL y lo que tarda
RUST_LOG=warn cargo run -p taquilla-gateway                          # solo avisos y errores (para medir)
```

La sintaxis es `nivel_por_defecto,módulo=nivel,...`. Los niveles, de más a menos ruido: `trace`, `debug`, `info`, `warn`, `error`. Sin la variable, `info`. En el compose el valor es `info,sqlx=warn`.

| Variable | Valores | Efecto |
|----------|---------|--------|
| `RUST_LOG` | Ver arriba | Filtro |
| `LOG_FORMAT` | `json` o ausente | JSON por línea, o texto |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | `http://localhost:4317` | Además, envía los *spans* a Jaeger |

### Seguir una compra por su `correlation_id`

Cada compra lleva un identificador que viaja por HTTP, gRPC y los eventos. Si lo envías tú en la cabecera `x-correlation-id`, puedes buscarlo después; si no, el `gateway` genera uno y lo devuelve en la respuesta.

```bash
curl -s -X POST localhost:8080/bookings -H 'content-type: application/json' \
  -H 'idempotency-key: guia-traza-1' -H 'x-correlation-id: guia-traza-0001' \
  -d '{"session_id": "9c3d2b7a-0000-4000-8000-000000000008", "quantity": 2}'

for s in gateway booking payments tickets notifications; do
  echo "$s: $(docker compose logs --no-log-prefix $s | grep -c guia-traza-0001)"
done
```

Una línea JSON del `gateway`:

```json
{"timestamp":"2026-12-10T17:14:38.407699Z","level":"INFO",
 "fields":{"message":"finished processing request","latency":"1 ms","status":201},
 "target":"tower_http::trace::on_response",
 "span":{"correlation_id":"guia-traza-0001","method":"POST","uri":"/bookings","name":"request"}}
```

Con `jq`, el JSON se consulta como una base de datos:

```bash
# La historia completa de una compra, en orden, de todos los servicios
docker compose logs --no-log-prefix gateway booking payments tickets notifications \
  | jq -rs 'map(select(.span.correlation_id == "guia-traza-0001")) | sort_by(.timestamp)[]
            | "\(.timestamp[11:23])  \(.target)  \(.fields.message)"'

# Solo avisos y errores de booking
docker compose logs --no-log-prefix booking | jq -c 'select(.level == "WARN" or .level == "ERROR")'

# Cuántos eventos procesó cada consumidor, por resultado
docker compose logs --no-log-prefix payments | jq -r 'select(.fields.outcome) | .fields.outcome' | sort | uniq -c
```

| Campo | Contenido |
|-------|-----------|
| `timestamp`, `level` | Cuándo y gravedad |
| `fields.message` y demás `fields` | El evento y sus datos |
| `target` | El módulo de Rust que lo emitió |
| `span` | El contexto: `correlation_id`, y según el caso `method` y `uri` (HTTP), `path` (gRPC) o `consumer`, `subject` y `event_id` (eventos) |

## Métricas con Prometheus

Cada servicio publica sus métricas en `/metrics`, en texto:

```bash
curl -s localhost:9091/metrics | grep -v '^#' | grep -v _bucket
```

```text
taquilla_bookings_total{outcome="created"} 501
taquilla_bookings_total{outcome="sold_out"} 1499
taquilla_events_total{consumer="booking",outcome="applied"} 959
taquilla_outbox_published_total 756
taquilla_outbox_pending 0
taquilla_reserve_duration_seconds_count 2000
```

Prometheus las recoge cada 5 segundos ([`deploy/prometheus.yml`](../../deploy/prometheus.yml)) y guarda la historia. Solo está en el modo Docker Compose.

### Primer vistazo

1. Abre <http://localhost:9090/targets>: los seis destinos deben estar **UP**. Si uno está **DOWN**, la columna *Error* dice por qué.
2. Ve a **Query**, escribe `up` y pulsa *Execute*: un `1` por servicio.
3. Cambia a la pestaña **Graph** para ver cualquier consulta en el tiempo.

### Catálogo de métricas

| Métrica | Tipo | Etiquetas | Quién la expone | Qué cuenta |
|---------|------|-----------|-----------------|------------|
| `http_requests_total` | contador | `method`, `route`, `status` | `catalog`, `gateway`, `tickets` | Peticiones HTTP atendidas |
| `http_request_duration_seconds` | histograma | `method`, `route` | Los mismos | Duración de cada petición |
| `taquilla_bookings_total` | contador | `outcome` | `booking` | Intentos de reserva por resultado: `created`, `replayed` (reintento idempotente), `sold_out`, `invalid` y `error` |
| `taquilla_reserve_duration_seconds` | histograma | | `booking` | Lo que tarda `ReserveTickets` |
| `taquilla_events_total` | contador | `consumer`, `outcome` | Los cuatro consumidores | Eventos por resultado: `applied`, `duplicate`, `retried`, `dead_lettered` |
| `taquilla_outbox_pending` | *gauge* | | Quien publica eventos | Eventos escritos y aún no enviados a NATS |
| `taquilla_outbox_published_total` | contador | | Los mismos | Eventos enviados a NATS |
| `taquilla_door_scans_total` | contador | `result` | `tickets` | Validaciones en la puerta: `admitted`, `already_used`, `forged`, `unknown` |

Prometheus añade a todas la etiqueta `instance` (`booking:9091`, `gateway:8080`...) y la métrica `up`.

Los tres tipos se consultan de forma distinta:

| Tipo | Comportamiento | Se consulta con |
|------|----------------|-----------------|
| Contador | Solo sube (vuelve a 0 si el servicio reinicia) | `rate(m[1m])`: incremento por segundo |
| *Gauge* | Sube y baja | Directamente: `m` |
| Histograma | Genera `m_bucket{le="..."}`, `m_sum` y `m_count` | `histogram_quantile(0.95, sum by (le) (rate(m_bucket[1m])))` |

### Consultas listas para copiar

**Tráfico y errores**

```promql
# Peticiones por segundo en el gateway, por ruta y código
sum by (route, status) (rate(http_requests_total{instance="gateway:8080"}[1m]))

# Porcentaje de respuestas 5xx (debería ser 0)
100 * sum(rate(http_requests_total{status=~"5.."}[5m])) / sum(rate(http_requests_total[5m]))

# Latencia p50, p95 y p99 de cada ruta del gateway
histogram_quantile(0.50, sum by (le, route) (rate(http_request_duration_seconds_bucket{instance="gateway:8080"}[1m])))
histogram_quantile(0.95, sum by (le, route) (rate(http_request_duration_seconds_bucket{instance="gateway:8080"}[1m])))
histogram_quantile(0.99, sum by (le, route) (rate(http_request_duration_seconds_bucket{instance="gateway:8080"}[1m])))
```

**Venta**

```promql
# Reservas por segundo, por resultado
sum by (outcome) (rate(taquilla_bookings_total[1m]))

# Porcentaje de intentos rechazados por aforo
100 * sum(rate(taquilla_bookings_total{outcome="sold_out"}[5m])) / sum(rate(taquilla_bookings_total[5m]))

# p95 de la reserva en booking
histogram_quantile(0.95, sum by (le) (rate(taquilla_reserve_duration_seconds_bucket[1m])))

# Duración media de la reserva
rate(taquilla_reserve_duration_seconds_sum[1m]) / rate(taquilla_reserve_duration_seconds_count[1m])
```

**Eventos y saga**

```promql
# Eventos procesados por segundo, por consumidor
sum by (consumer) (rate(taquilla_events_total{outcome="applied"}[1m]))

# Reintentos y mensajes muertos: deberían ser 0 en funcionamiento normal
sum by (consumer, outcome) (increase(taquilla_events_total{outcome=~"retried|dead_lettered"}[10m]))

# Eventos pendientes de publicar: sube bajo carga y debe volver a 0
taquilla_outbox_pending

# ¿Lleva el outbox más de un minuto sin vaciarse? (candidata a alerta)
min_over_time(taquilla_outbox_pending[1m]) > 0
```

**Totales desde que arrancó** (sirven tras una ráfaga corta, donde `rate` no ve nada):

```promql
sum by (outcome) (taquilla_bookings_total)
sum by (consumer, outcome) (taquilla_events_total)
histogram_quantile(0.95, sum by (le) (taquilla_reserve_duration_seconds_bucket))
```

### Cómo leer los valores

| Señal | Normal | Preocupante |
|-------|--------|-------------|
| `up` | 1 en los seis | 0: el servicio no responde a `/metrics` |
| `status="5xx"` | 0 | Cualquier valor sostenido |
| `status="409"` en `/bookings` | Sube al agotarse una sesión | No es un error: es aforo agotado |
| `outcome="sold_out"` | Alto durante una apertura | Alto en una sesión con plazas: revisar inventario |
| p99 de `/bookings` | Decenas de milisegundos | Segundos: `booking` o PostgreSQL saturados |
| `taquilla_outbox_pending` | 0, con picos breves bajo carga | Crece sin bajar: el *relay* no llega a NATS |
| `outcome="retried"` | 0 | Crece: un consumidor falla al procesar (mira sus logs) |
| `outcome="dead_lettered"` | 0 | Cualquier incremento es un evento que nadie procesó. Tras ejecutar las pruebas contra el mismo NATS aparece ruido ([guía 3](03-pruebas.md#cómo-se-aíslan)) |

> [!CAUTION]
> Tres tropiezos habituales con PromQL:
>
> - **`rate()` vacío o `NaN` tras una ráfaga corta.** Si toda la carga cabe entre dos lecturas (5 s), el contador aparece ya con su valor final y no hay incremento que medir. Usa los totales, o una carga más larga.
> - **La ventana de `rate` debe cubrir al menos cuatro lecturas**: con lecturas cada 5 s, `[30s]` como mínimo; `[1m]` va bien.
> - **Los percentiles de un histograma son aproximados**: se interpolan dentro de cada intervalo (`le`). Sirven para ver órdenes de magnitud y tendencias, no para comparar 41 ms con 43 ms. Para eso están los percentiles exactos de `oha` u `opening.py`.

### Sin Prometheus

En modo nativo no hay Prometheus, pero `/metrics` sigue ahí:

```bash
watch -n 1 "curl -s localhost:9091/metrics | grep -E '^taquilla_(bookings_total|outbox_pending|events_total)'"
```

Para apuntar el Prometheus del compose a servicios nativos, sustituye los destinos de [`deploy/prometheus.yml`](../../deploy/prometheus.yml) por `host.docker.internal:3000`, `host.docker.internal:9091`, etc. (en Linux añade `extra_hosts: ["host.docker.internal:host-gateway"]` al servicio `prometheus`) y arranca solo `docker compose up -d prometheus`.

## Trazas con Jaeger

Una **traza** es el recorrido de una operación con el tiempo de cada tramo (*span*). En el compose, los servicios las envían a Jaeger.

1. Abre <http://localhost:16686>.
2. En **Service**, elige `booking`.
3. En **Tags**, escribe `correlation_id=guia-traza-0001` (el de la compra de [más arriba](#seguir-una-compra-por-su-correlation_id)).
4. Pulsa **Find Traces** y abre una.

Para `booking` verás la llamada gRPC con el *span* de la reserva dentro, y una traza más por cada evento que procesó:

| *Span* | Servicio | Qué mide |
|--------|----------|----------|
| `request` | `gateway`, `catalog`, `tickets` | La petición HTTP entera |
| `grpc` | `booking` | La llamada gRPC |
| `reserve` | `booking` | La transacción de reserva (dentro de `grpc`) |
| `event` | Los consumidores | El procesamiento de un evento: etiquetas `consumer`, `subject`, `event_id` |

```text
booking   grpc ────────────────────────── 1,19 ms
            └─ reserve ────────────────── 1,08 ms
```

Casi todo el tiempo de la llamada es la transacción SQL: para acelerar `ReserveTickets`, el sitio donde mirar es la base.

> [!NOTE]
> Taquilla no propaga el contexto de traza estándar (`traceparent`) entre servicios, así que **cada servicio tiene su propia traza** de la compra. Se reúnen buscando el mismo `correlation_id` en cada servicio. Unirlas en un solo árbol es el ejercicio 4 del [capítulo 16](../curso/16-observabilidad-produccion.md#pruébalo-tú).

Otras búsquedas útiles en Jaeger: **Min Duration** `100ms` para encontrar las operaciones lentas, **Operation** `event` para ver solo consumidores, y la pestaña **Compare** para enfrentar una traza rápida con una lenta.

También funciona en nativo, dejando solo Jaeger en Docker (hay que publicar su puerto OTLP, que el compose no expone):

```bash
docker run -d --name jaeger-dev -p 16686:16686 -p 4317:4317 jaegertracing/jaeger:2.11.0
OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4317 cargo run -p taquilla-booking
```

## El bus: NATS JetStream

NATS sirve su estado por HTTP en el puerto 8222. Lo que más interesa es **cuánto trabajo tiene pendiente cada consumidor**:

```bash
curl -s 'localhost:8222/jsz?consumers=1' \
  | jq -r '.account_details[].stream_detail[].consumer_detail[] | "\(.name)\tpendientes=\(.num_pending)\ten_curso=\(.num_ack_pending)\treentregados=\(.num_redelivered)"'
```

```text
payments        pendientes=0   en_curso=0   reentregados=0
booking         pendientes=0   en_curso=0   reentregados=0
tickets         pendientes=0   en_curso=0   reentregados=0
notifications   pendientes=0   en_curso=0   reentregados=0
```

| Campo | Significado | Si no es 0 |
|-------|-------------|------------|
| `num_pending` | Eventos que el consumidor aún no ha recibido | Va con retraso: produce más de lo que consume, o está parado |
| `num_ack_pending` | Recibidos y sin confirmar | Normal mientras trabaja; si no baja, el consumidor está colgado |
| `num_redelivered` | Entregados más de una vez | Hubo fallos o tiempos de espera agotados (30 s) |

Durante una apertura de venta larga, `payments` llegó a acumular 38.000 eventos pendientes ([guía 4](04-pruebas-de-carga.md#una-apertura-larga-dónde-se-forma-la-cola)): esta consulta es la que lo detecta.

| Ruta del monitor | Qué enseña |
|------------------|------------|
| `/healthz` | Si NATS está sano |
| `/varz` | Versión, conexiones, mensajes entrantes y salientes, memoria |
| `/connz` | Quién está conectado |
| `/jsz` | Resumen de JetStream: `streams`, `consumers`, `messages`, `bytes` |
| `/jsz?consumers=1` | Detalle por consumidor |

Todos los eventos viven en un único *stream*, `TAQUILLA`, con asuntos `taquilla.<servicio>.<evento>` (por ejemplo `taquilla.booking.seats_reserved`). Los que fallan cinco veces acaban en `taquilla.dlq.<consumidor>`, la cola de mensajes muertos. Con el [CLI de NATS](https://github.com/nats-io/natscli) (opcional) se pueden leer:

```bash
nats stream info TAQUILLA
nats consumer report TAQUILLA
nats sub 'taquilla.>'                    # ver pasar los eventos en directo
nats stream view TAQUILLA --subject 'taquilla.dlq.>'      # los mensajes muertos
```

## La base: PostgreSQL

```bash
docker compose exec postgres psql -U taquilla -d taquilla        # consola interactiva
sql() { docker compose exec -T postgres psql -U taquilla -d taquilla -c "$1"; }      # o una función para el shell
```

### Estado del negocio

| Tabla | Dueño | Contiene |
|-------|-------|----------|
| `shows`, `sessions` | `catalog` | Espectáculos y sesiones publicados |
| `inventory` | `booking` | Aforo y plazas vendidas por sesión |
| `bookings` | `booking` | Reservas y su estado |
| `charges` | `payments` | Cobros confirmados, rechazados y reembolsados |
| `tickets` | `tickets` | Entradas emitidas y cuándo se usaron |
| `notifications` | `notifications` | Avisos enviados |
| `outbox` | Todos los que publican | Eventos por publicar y publicados |
| `processed_events` | Todos los que consumen | Qué evento aplicó ya cada consumidor (idempotencia) |

```sql
-- Reservas por estado
select status, count(*), sum(quantity) as plazas from bookings group by status order by 1;

-- La invariante: lo vendido coincide con las reservas vivas y no supera el aforo
select i.session_id, i.capacity, i.sold,
       coalesce(sum(b.quantity) filter (where b.status in ('pending', 'paid', 'issued')), 0) as reservadas
from inventory i left join bookings b on b.session_id = i.session_id
group by i.session_id, i.capacity, i.sold
having i.sold > i.capacity
    or i.sold <> coalesce(sum(b.quantity) filter (where b.status in ('pending', 'paid', 'issued')), 0);
-- Debe devolver 0 filas.

-- Eventos sin publicar y antigüedad del más viejo
select count(*) as pendientes, now() - min(created_at) as espera from outbox where published_at is null;

-- Reservas pendientes de cobro desde hace más de un minuto (¿payments atascado?)
select count(*) from bookings where status = 'pending' and expires_at < now() + interval '9 minutes';

-- ¿Algún cobro duplicado? Debe devolver 0 filas.
select booking_id, count(*) from charges group by 1 having count(*) > 1;
```

### Estado del servidor

```sql
-- Conexiones por estado. «idle in transaction» sostenido es mala señal
select state, count(*) from pg_stat_activity where datname = 'taquilla' group by 1;

-- Consultas en curso que llevan más de un segundo
select pid, now() - query_start as lleva, state, left(query, 80) as consulta
from pg_stat_activity where state <> 'idle' and now() - query_start > interval '1 second';

-- Bloqueos: quién espera a quién
select pid, pg_blocking_pids(pid) as bloqueado_por, left(query, 60) as consulta
from pg_stat_activity where cardinality(pg_blocking_pids(pid)) > 0;

-- Tamaño de las tablas y uso de índices
select relname, n_live_tup as filas, seq_scan, idx_scan,
       pg_size_pretty(pg_total_relation_size(relid)) as tamaño
from pg_stat_user_tables order by n_live_tup desc;
```

Cada servicio abre un *pool* de **10 conexiones como máximo**. Si ves unas 10 conexiones `active` de forma sostenida y la latencia sube, las peticiones están haciendo cola por una conexión: el límite es la base, no el servicio.

Para ver el plan de una consulta concreta, `explain (analyze, buffers) select ...`. Para ver **todas** las consultas con su duración sin tocar PostgreSQL, arranca el servicio con `RUST_LOG=info,sqlx=debug`.

## CPU y memoria

```bash
docker stats --no-stream --format 'table {{.Name}}\t{{.CPUPerc}}\t{{.MemUsage}}'     # modo compose
```

```text
NAME                          CPU %     MEM USAGE / LIMIT
taquilla-rs-postgres-1        121.39%   156.2MiB / 15.71GiB
taquilla-rs-booking-1         49.10%    11.73MiB / 15.71GiB
taquilla-rs-gateway-1         26.46%    12.14MiB / 15.71GiB
taquilla-rs-nats-1            14.95%    51.2MiB / 15.71GiB
taquilla-rs-payments-1        1.88%     5.578MiB / 15.71GiB
```

(Medido durante una apertura de venta a 900 reservas por segundo; 100 % es un núcleo entero.)

En nativo:

```bash
top -p "$(pgrep -d, taquilla)"                 # Linux: todos los servicios
ps -o pid,rss,pcpu,comm -p "$(pgrep -d, taquilla)"     # RSS en KB
```

Qué esperar: en reposo, cada servicio usa entre 3 y 12 MB y 0 % de CPU. Bajo carga, la memoria apenas se mueve (no hay recolector de basura ni JIT) y la CPU crece con el tráfico. Si la memoria de un servicio crece sin parar, hay una fuga o una cola sin límite.

## Perfilar la CPU: flamegraph

Cuando las métricas dicen *que* algo es lento, el perfilador dice *dónde*. [`services/catalog/examples/profile.rs`](../../services/catalog/examples/profile.rs) sirve el catálogo con un perfilador por muestreo dentro del proceso (`pprof`), sin necesidad de `perf` ni de permisos especiales.

Requisitos: la base `bench` ([guía 4](04-pruebas-de-carga.md#antes-de-empezar)), `oha` y `cargo install inferno --locked`.

```bash
# 1. Arranca el catálogo perfilado: puerto 3200, muestrea 30 s y termina solo
DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/bench \
  cargo run --profile profiling -p taquilla-catalog --example profile &

# 2. Dale carga mientras muestrea
oha -z 25s -c 64 'http://127.0.0.1:3200/shows?city=madrid'

# 3. Cuando imprima "... stacks written to catalog.folded", dibuja
wait
inferno-flamegraph < catalog.folded > flamegraph.svg
open flamegraph.svg          # en el navegador: es interactivo
```

```text
profiling the catalog on http://127.0.0.1:3200 for 30 s
546 stacks written to catalog.folded
```

| Variable | Por defecto | Qué es |
|----------|-------------|--------|
| `PROFILE_SECONDS` | 30 | Cuánto dura el muestreo |
| `PROFILE_OUTPUT` | `catalog.folded` | Fichero de pilas |

El perfil `profiling` es el `release` de siempre **con símbolos**: mide el mismo código que en producción, pero el perfilador puede ponerle nombre a cada función. La primera compilación tarda unos tres minutos.

### Cómo se lee

```text
            ┌───────────────┐┌──────┐
            │ decode<Capac.>││ otro │        ← arriba: donde se gasta la CPU
       ┌────┴───────────────┴┴──────┴──┐┌─────────┐
       │ with_sessions                 ││ to_json │
┌──────┴───────────────────────────────┴┴─────────┴───┐
│ list_shows (handler)                                │   ← abajo: quien llama
└─────────────────────────────────────────────────────┘
```

- El **eje horizontal no es el tiempo**: es la proporción de muestras. Una caja el doble de ancha consumió el doble de CPU.
- Cada caja es una función; encima, las que llama.
- Busca **mesetas anchas en la parte alta**: funciones que consumen CPU por sí mismas.
- Clic en una caja para ampliarla; `Ctrl+F` busca por nombre (prueba `serde`, `sqlx` o `taquilla`).
- Lo que **no** sale es el tiempo de espera: un servicio que espera a la base aparece casi vacío. Para eso están las trazas.

El fichero `.folded` es texto, una línea por pila con su número de muestras, así que también se puede consultar sin dibujar:

```bash
# Las diez funciones que más CPU propia consumen
awk '{n=$NF; $NF=""; split($0, f, ";"); c[f[length(f)]] += n} END {for (k in c) print c[k], k}' catalog.folded | sort -rn | head
```

El análisis del *flamegraph* del catálogo y las dos mejoras que salieron de él están en el [capítulo 17](../curso/17-rendimiento-cierre.md) y en el [informe de rendimiento](../informe-rendimiento.md#3-flamegraph-de-catalog).

> [!TIP]
> Alternativas que perfilan cualquier binario sin modificarlo: [`samply`](https://github.com/mstange/samply) (`samply record target/profiling/taquilla-booking`, abre el visor de Firefox Profiler; funciona en macOS y Linux) y [`cargo flamegraph`](https://github.com/flamegraph-rs/flamegraph) (usa `perf` en Linux y `dtrace` en macOS). Compila siempre con `--profile profiling`.

## Micro-benchmarks con criterion

Miden funciones aisladas, en nanosegundos, con estadística. Están en [`crates/domain/benches/domain.rs`](../../crates/domain/benches/domain.rs).

```bash
cargo bench -p taquilla-domain --bench domain                    # todos (unos 2 minutos)
cargo bench -p taquilla-domain --bench domain -- pricing         # solo los que contienen "pricing"
```

```text
pricing/static          time:   [5.8751 ns 5.9645 ns 6.0799 ns]
Found 19 outliers among 100 measurements (19.00%)
pricing/dynamic         time:   [19.842 ns 20.354 ns 21.005 ns]
```

Los tres números son el intervalo de confianza: `[mínimo estimado  estimación  máximo estimado]`. El del centro es el que se cita. `outliers` son medidas alejadas del resto: muchas (como aquí, un 19 %) indican una máquina ruidosa.

### Comparar antes y después de un cambio

```bash
cargo bench -p taquilla-domain --bench domain -- --save-baseline antes
# ... cambias el código ...
cargo bench -p taquilla-domain --bench domain -- --baseline antes
```

La salida añade la comparación (este ejemplo es la mejora de búsqueda del capítulo 17):

```text
search/text/10000       time:   [83.1 µs 84.0 µs 85.2 µs]
                        change: [-48.9% -47.6% -46.2%] (p = 0.00 < 0.05)
                        Performance has improved.
```

| Veredicto | Significa |
|-----------|-----------|
| `Performance has improved` / `regressed` | Diferencia estadísticamente significativa |
| `Change within noise threshold` | Hay diferencia, pero menor que el ruido |
| `No change in performance detected` | Sin diferencia |

El informe con gráficas queda en `target/criterion/report/index.html`.

> [!WARNING]
> En un portátil o en una máquina compartida, el mismo código puede variar un 10-30 % entre ejecuciones. Fíate solo de diferencias grandes, cierra otros programas y repite. Si dos variantes están cerca, mídelas en el mismo proceso, como hace el grupo `substring` del propio fichero.

## Sesión completa: una apertura observada

Para juntarlo todo, con el compose en marcha:

| Paso | Terminal o pestaña | Qué hacer |
|------|--------------------|-----------|
| 1 | Navegador | <http://localhost:9090>, pestaña *Graph*: `sum by (outcome) (rate(taquilla_bookings_total[1m]))` |
| 2 | Navegador | Otra pestaña: `taquilla_outbox_pending` |
| 3 | Terminal A | `watch -n 2 "curl -s 'localhost:8222/jsz?consumers=1' \| jq -r '.account_details[].stream_detail[].consumer_detail[] \| \"\\(.name) \\(.num_pending)\"'"` |
| 4 | Terminal B | `watch -n 2 docker stats --no-stream` |
| 5 | Terminal C | La [apertura larga](04-pruebas-de-carga.md#una-apertura-larga-dónde-se-forma-la-cola) de la guía 4 |
| 6 | Navegador | Al terminar, Jaeger: servicio `booking`, *Min Duration* `50ms`, para ver las reservas más lentas |
| 7 | Terminal C | Las consultas de la [invariante](#estado-del-negocio) en PostgreSQL |

## Problemas frecuentes

| Síntoma | Causa | Arreglo |
|---------|-------|---------|
| Un destino **DOWN** en Prometheus | El servicio no arrancó o no está sano | `docker compose ps` y `docker compose logs <servicio>` |
| Prometheus no muestra nada en modo nativo | Sus destinos son nombres de contenedor | Ver [Sin Prometheus](#sin-prometheus) |
| Una consulta con `rate` devuelve vacío | Ráfaga más corta que el intervalo de lectura, o ventana demasiado pequeña | Usa los totales, o `[1m]` |
| Jaeger no lista ningún servicio | Los servicios no tienen `OTEL_EXPORTER_OTLP_ENDPOINT` (modo nativo), o aún no han emitido nada | Haz una petición; en nativo, exporta la variable |
| Jaeger no encuentra el `correlation_id` | Buscas en un servicio por el que esa compra no pasó, o fuera del intervalo *Lookback* | Cambia de servicio; amplía *Lookback* |
| `catalog.folded` casi vacío | No hubo carga durante el muestreo | Lanza `oha` dentro de los 30 s |
| El *flamegraph* solo muestra direcciones hexadecimales | Compilado sin símbolos | Usa `--profile profiling`, no `--release` |
| `docker compose logs ... \| jq` falla con `parse error` | Mezcla de líneas que no son JSON (un servicio arrancado con formato texto) | Añade `--no-log-prefix`, o filtra con `jq -R 'fromjson?'` |
