# 4 · Pruebas de carga: simular una apertura de venta

<!-- course: summary="Tres simulaciones, de menos a más: lectura del catálogo con oha, apertura de venta contra booking comprobando que no se sobrevende, y apertura con la saga completa vista desde Prometheus." -->

El momento difícil de una plataforma de entradas es la **apertura de venta**: miles de personas piden las mismas plazas en el mismo segundo. Esta guía simula ese momento de tres formas, de la más simple a la más completa, y enseña a leer el resultado.

| Simulación | Qué ejercita | Qué responde | Herramienta |
|------------|--------------|--------------|-------------|
| [A · Lectura del catálogo](#a-lectura-del-catálogo-con-oha) | `catalog` + PostgreSQL | ¿Cuántas peticiones por segundo y con qué latencia? | `oha` |
| [B · Apertura de venta](#b-apertura-de-venta-aceptadas--aforo) | `gateway` + `booking` + PostgreSQL | ¿Se vende **exactamente** el aforo, ni una plaza de más? | `opening.sh` |
| [C · Apertura con la saga completa](#c-apertura-con-la-saga-completa) | Los seis servicios + NATS + Prometheus | ¿Qué pasa **después** de reservar: cobros, entradas, rechazos, colas? | `opening.py` + Prometheus |

## Antes de empezar

**Herramientas.** [`oha`](https://github.com/hatoo/oha) (`cargo install oha --locked` o `brew install oha`), Python 3 y `sqlx-cli` ([guía 1](01-puesta-en-marcha.md#según-lo-que-vayas-a-hacer)).

**Compila en `release`.** Medir un binario de depuración no dice nada: puede ser diez veces más lento.

```bash
cargo build --release -p taquilla-catalog -p taquilla-booking -p taquilla-gateway
```

Tarda unos tres minutos (el perfil usa LTO completo). Los binarios quedan en `target/release/`.

**Crea la base `bench`.** Las simulaciones A y B usan una base aparte, con datos generados, para no mezclar con la de desarrollo:

```bash
docker compose up -d postgres
docker compose exec -T postgres psql -U taquilla -c "create database bench"
sqlx migrate run --database-url postgres://taquilla:taquilla@localhost:5432/bench
docker compose exec -T postgres psql -q -U taquilla -d bench < bench/load/seed.sql
```

[`bench/load/seed.sql`](../../bench/load/seed.sql) crea 2.000 espectáculos en 8 ciudades con 3 sesiones cada uno, más una sesión especial de aforo conocido para la simulación B. Compruébalo:

```bash
docker compose exec -T postgres psql -U taquilla -d bench -tAc \
  "select (select count(*) from shows), (select count(*) from sessions), (select count(*) from inventory)"
```

```text
2001|6001|6001
```

> [!TIP]
> **Reglas para que una medida valga algo.** Cierra lo que consuma CPU (el IDE indexando, otra compilación). Lanza cada prueba dos o tres veces y quédate con el orden de magnitud, no con el tercer decimal. Compara siempre A contra B en la misma máquina y el mismo día. El generador de carga corre en tu misma máquina y le quita CPU al servicio: los números absolutos son pesimistas.

## A. Lectura del catálogo con `oha`

```bash
DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/bench RUST_LOG=warn \
  CATALOG_ADDR=127.0.0.1:3000 target/release/taquilla-catalog &

oha -z 15s -c 64 'http://127.0.0.1:3000/shows?city=madrid'

kill %1        # para el catálogo al terminar
```

`-z 15s` es la duración; `-c 64`, las conexiones simultáneas. `oha` muestra una pantalla interactiva mientras trabaja (añade `--no-tui` para que solo imprima el resumen):

```text
Summary:
  Success rate:	100.00%
  Total:	15004.9968 ms
  Slowest:	61.1110 ms
  Fastest:	9.3921 ms
  Average:	13.9288 ms
  Requests/sec:	4593.8030

Response time histogram:
   9.392 ms [1]     |
  14.564 ms [50111] |■■■■■■■■■■■■■■■■■■■■■■■■■■■■■■■■
  19.736 ms [17754] |■■■■■■■■■■■
  24.908 ms [867]   |
  ...

Response time distribution:
  50.00% in 13.5744 ms
  95.00% in 17.7870 ms
  99.00% in 20.2916 ms
  99.90% in 28.2926 ms

Status code distribution:
  [200] 68867 responses
```

### Cómo leer la salida de oha

| Línea | Qué mirar |
|-------|-----------|
| `Success rate` | Debe ser 100 %. Si no, mira `Status code distribution` y `Error distribution` antes que nada: un servicio que responde errores muy rápido «gana» cualquier *benchmark* |
| `Requests/sec` | El caudal. Solo es comparable con la misma concurrencia (`-c`) |
| `50.00%` (p50, la mediana) | La experiencia típica |
| `99.00%` (p99) | La experiencia del 1 % con peor suerte. En una apertura de venta, ese 1 % son cientos de personas. **Es el número que importa** |
| `Slowest` | Un único caso: anecdótico, pero si es de segundos, algo se bloqueó |
| El histograma | La forma: una sola montaña es sano; dos montañas indican dos caminos distintos (caché y no caché, o esperas por el *pool*) |

Variaciones útiles:

```bash
oha -z 15s -c 8   'http://127.0.0.1:3000/shows?city=madrid'      # poca concurrencia: la latencia «pura»
oha -z 15s -c 256 'http://127.0.0.1:3000/shows?city=madrid'      # mucha: ¿dónde se forma la cola?
oha -z 15s -q 500 'http://127.0.0.1:3000/shows?city=madrid'      # caudal fijo de 500/s: latencia a carga constante
oha -n 20000 -c 64 'http://127.0.0.1:3000/shows?q=jazz'          # número fijo de peticiones
```

Mientras corre, mira quién trabaja: `docker stats --no-stream` enseña la CPU de PostgreSQL y `top -p "$(pgrep taquilla-catalog)"`, la del servicio. En esta prueba PostgreSQL usa más CPU que el catálogo: el límite está en la base, no en Rust. El análisis completo, incluida la comparación con Spring Boot, está en el [informe de rendimiento](../informe-rendimiento.md).

## B. Apertura de venta: aceptadas = aforo

Esta es la prueba que importa de verdad. No mide velocidad: mide **corrección bajo presión**. [`bench/load/opening.sh`](../../bench/load/opening.sh) hace todo:

```mermaid
flowchart LR
    A["1 · Deja la sesión de prueba<br/>a cero con el aforo pedido"] --> B["2 · Arranca booking y gateway<br/>en release contra la base bench"]
    B --> C["3 · opening.py: 64 hilos piden<br/>plazas de la misma sesión,<br/>cada petición con su idempotency-key"]
    C --> D["4 · Compara las respuestas HTTP<br/>con lo que quedó en la base"]
```

```bash
bench/load/opening.sh 1000 1 100
#                     │    │ └── aforo de la sesión
#                     │    └──── entradas por comprador
#                     └───────── compradores (peticiones)
```

```text
requests: 1000 in 0.5 s (2121/s)
status codes: {201: 100, 409: 900}
latency ms: p50 20.9 · p95 64.9 · p99 76.3
accepted: 100 bookings x 1 = 100 places
database: sold=100 capacity=100 bookings=100
```

### Cómo leer el resultado

| Línea | Significado | Qué debe cumplirse |
|-------|-------------|--------------------|
| `status codes: {201: 100, 409: 900}` | 100 reservas aceptadas, 900 rechazadas por aforo agotado | Solo `201` y `409`. Un `500` o un `503` es un fallo |
| `accepted: 100 bookings x 1 = 100 places` | Plazas vendidas según las respuestas HTTP | **Igual al aforo** |
| `database: sold=100 capacity=100 bookings=100` | Lo que dice PostgreSQL | `sold` = aforo, y `bookings` = aceptadas |

Las tres cifras deben coincidir. Si `sold` supera a `capacity`, hay **sobreventa**. Si se queda corto habiendo compradores rechazados, hay **infraventa** (se rechazó a alguien con plazas libres). Ninguna de las dos debe ocurrir nunca.

> [!NOTE]
> Durante la prueba, el terminal se llena de líneas `ERROR ... ResourceExhausted: not enough capacity`. Es `booking` registrando cada rechazo por aforo: son los 900 `409` esperados, no un problema.

### Probar las tres estrategias

El capítulo 12 implementa tres formas de no sobrevender. Se eligen con `BOOKING_STRATEGY`:

```bash
for strategy in atomic pessimistic optimistic; do
  echo "== $strategy"
  BOOKING_STRATEGY=$strategy bench/load/opening.sh 3000 2 1000 2>/dev/null
done
```

Resultado en una máquina de 4 núcleos (3.000 compradores de 2 entradas, 1.000 plazas):

| Estrategia | Cómo evita la sobreventa | Aceptadas | `sold` | Peticiones/s | p50 | p99 |
|------------|--------------------------|-----------|--------|--------------|-----|-----|
| `atomic` | Un `UPDATE ... WHERE sold + n <= capacity` | 500 | 1.000 | 2.189 | 20,3 ms | 80,2 ms |
| `pessimistic` | `SELECT ... FOR UPDATE` y después actualiza | 500 | 1.000 | 2.001 | 23,4 ms | 101,3 ms |
| `optimistic` | Columna `version` y reintento si otro se adelantó | 500 | 1.000 | 2.042 | 19,8 ms | 96,9 ms |

Las tres venden exactamente 1.000 plazas. La diferencia está en la cola de latencias: `atomic` hace un solo viaje a la base. La comparación a fondo (con más escenarios) está en [`estrategias-reserva.md`](../curso/estrategias-reserva.md).

### Variaciones para experimentar

```bash
bench/load/opening.sh 5000 4 1000      # 4 entradas por comprador: 250 aceptadas
bench/load/opening.sh 2000 3 1000      # 3 no divide a 1000: 333 aceptadas, sold=999 y 1 plaza libre
bench/load/opening.sh 20000 1 20000    # todas caben: mide el caudal de escritura sin rechazos
```

El segundo caso es instructivo: `sold=999` con compradores rechazados **no** es infraventa, porque nadie pedía una sola entrada.

### Por qué no sirve `oha` para esto

`oha` repite la misma petición con las mismas cabeceras. Con la misma `idempotency-key`, `booking` reconocería todas como **un reintento de la misma compra** y reservaría una sola vez (que es justo lo que debe hacer). [`opening.py`](../../bench/load/opening.py) genera una clave distinta por petición: cada una es un comprador diferente. Solo usa la biblioteca estándar de Python, y sus opciones son:

| Opción | Por defecto | Qué es |
|--------|-------------|--------|
| `--requests` | 3000 | Compradores |
| `--workers` | 64 | Hilos concurrentes |
| `--quantity` | 2 | Entradas por comprador |
| `--session` | La de `seed.sql` | Sesión que se compra |
| `--host`, `--port` | `127.0.0.1`, `8080` | Dónde está el `gateway` |

## C. Apertura con la saga completa

La simulación B se detiene en la reserva: no hay NATS, así que nadie cobra ni emite. Esta tercera usa **el sistema entero** y lo observa con Prometheus mientras trabaja.

**1. Levanta todo.**

```bash
docker compose up -d --build      # o, si ya lo tenías, docker compose up -d
docker compose ps                 # los seis servicios (healthy)
```

**2. Publica un espectáculo con un aforo pequeño y conocido.** Al publicarlo, `catalog` emite `ShowPublished` y `booking` lo añade a su inventario:

```bash
SHOW=$(curl -s -X POST localhost:3000/shows -H 'content-type: application/json' -d '{
  "title": "Apertura de venta: gira 2027", "kind": "concert",
  "city": "Madrid", "venue": "Estadio Metropolitano",
  "sessions": [{"starts_at": "2027-07-01T20:00:00Z", "price": 4000,
                "capacity": {"type": "general", "layout": {"capacity": 1000}}}]
}' | jq -r .id)
SESSION=$(curl -s localhost:3000/shows/$SHOW/sessions | jq -r '.[0].id')
echo "$SESSION"
```

**3. (Opcional) Deja abierta la disponibilidad en directo** en otro terminal, para ver cómo baja:

```bash
curl -sN localhost:8080/sessions/$SESSION/availability
```

**4. Abre la venta:** 2.000 compradores de 2 entradas para 1.000 plazas.

```bash
python3 bench/load/opening.py --session "$SESSION" --requests 2000 --workers 64 --quantity 2
```

```text
requests: 2000 in 1.5 s (1373/s)
status codes: {201: 501, 409: 1499}
latency ms: p50 34.9 · p95 86.7 · p99 104.2
accepted: 501 bookings x 2 = 1002 places
```

**¿1.002 plazas con un aforo de 1.000? No es sobreventa.** Aquí la saga está viva: mientras los compradores siguen llegando, `payments` ya ha rechazado algún cobro, `booking` ha cancelado esa reserva y sus dos plazas **han vuelto a la venta**, donde otro comprador las ha tomado. Se han *aceptado* 501 reservas, pero nunca hubo más de 1.000 plazas retenidas a la vez. La cuenta correcta se hace en la base, cuando todo se asienta.

**5. Espera a que la saga termine** (unos 15 segundos: los cobros simulados tardan entre 50 y 400 ms y van de 8 en 8) **y cuenta.**

```bash
sql() { docker compose exec -T postgres psql -U taquilla -d taquilla -c "$1"; }

sql "select status, count(*), sum(quantity) as places
     from bookings where session_id = '$SESSION' group by status order by 1"
sql "select sold, capacity from inventory where session_id = '$SESSION'"
```

```text
  status   | count | places
-----------+-------+--------
 cancelled |    44 |     88
 issued    |   457 |    914
(2 rows)

 sold | capacity
------+----------
  914 |     1000
(1 row)
```

### Cómo leer las tablas

| Comprobación | En este resultado | Regla |
|--------------|-------------------|-------|
| Plazas de las reservas vivas (`pending` + `paid` + `issued`) = `sold` | 914 = 914 | Siempre. Si no cuadra, el inventario y las reservas se han separado |
| `sold` ≤ `capacity` | 914 ≤ 1.000 | Siempre |
| No queda nada en `pending` ni `paid` | Solo `issued` y `cancelled` | Cuando la saga ha terminado. Si queda `pending` mucho tiempo, `payments` no da abasto o está parado |
| `cancelled` ≈ 10 % de las aceptadas | 44 de 501 | La pasarela simulada rechaza uno de cada diez cobros |
| `issued` + `cancelled` = aceptadas | 457 + 44 = 501 | Ninguna reserva se ha perdido por el camino |

Quedan 86 plazas libres: las de los cobros rechazados **después** de que la venta se agotara, cuando ya no quedaban compradores intentándolo. En un sistema real volverían a salir a la venta, que es exactamente lo que harían aquí si lanzas otra tanda.

El resto de las tablas cuenta la misma historia desde cada servicio:

```bash
sql "select status, count(*) from charges group by 1"                 # payments: cobros confirmados y rechazados
sql "select count(*) from tickets t join bookings b on b.id = t.booking_id
     where b.session_id = '$SESSION'"                                  # tickets: 2 entradas por reserva emitida
sql "select kind, count(*) from notifications group by 1"             # notifications: un aviso por desenlace
sql "select count(*) filter (where published_at is null) as pending, count(*) as total from outbox"
```

`pending = 0` en la última consulta significa que todos los eventos escritos en el *outbox* se han publicado en NATS.

### Verlo en Prometheus mientras ocurre

Abre <http://localhost:9090>, pestaña **Query**, y pega estas consultas (la [guía 5](05-monitorizacion.md#métricas-con-prometheus) explica cada métrica):

| Pregunta | Consulta |
|----------|----------|
| ¿Cuántas reservas se aceptaron y cuántas se rechazaron por aforo? | `sum by (outcome) (taquilla_bookings_total)` |
| ¿Qué porcentaje se quedó sin entrada? | `100 * sum(taquilla_bookings_total{outcome="sold_out"}) / sum(taquilla_bookings_total)` |
| ¿Cuánto tardó `booking` en reservar (p95)? | `histogram_quantile(0.95, sum by (le) (taquilla_reserve_duration_seconds_bucket))` |
| ¿Qué respondió el `gateway`? | `sum by (route, status) (http_requests_total{instance="gateway:8080"})` |
| ¿Cuántos eventos ha procesado cada consumidor? | `sum by (consumer, outcome) (taquilla_events_total)` |
| ¿Queda algo sin publicar? | `taquilla_outbox_pending` |

Resultado tras la prueba anterior:

```text
taquilla_bookings_total{outcome="created"}    501
taquilla_bookings_total{outcome="sold_out"}  1499
porcentaje sin entrada                        74,95 %
p95 de la reserva                             0,092 s
taquilla_events_total{consumer="payments", outcome="applied"}       545
taquilla_events_total{consumer="booking", outcome="applied"}        959
taquilla_events_total{consumer="tickets", outcome="applied"}        457
taquilla_events_total{consumer="notifications", outcome="applied"}  501
```

> [!WARNING]
> **Una ráfaga corta no se ve con `rate()`.** Esta prueba dura 1,5 segundos y Prometheus lee las métricas cada 5: toda la ráfaga cae entre dos lecturas. Un contador que aparece ya con su valor final no tiene «incremento», y `rate(...[5m])` devuelve vacío o `NaN`. Por eso las consultas de arriba usan los contadores **acumulados**, sin `rate`. Para ver tasas por segundo hace falta una carga que dure al menos medio minuto, como la siguiente.

### Una apertura larga: dónde se forma la cola

Con una sesión grande, la carga dura lo bastante para verla evolucionar. La «Final de copa» de los datos de ejemplo tiene 57.000 plazas:

```bash
python3 bench/load/opening.py --session 9c3d2b7a-0000-4000-8000-000000000006 \
  --requests 40000 --workers 64 --quantity 1
```

```text
requests: 40000 in 42.9 s (931/s)
status codes: {201: 40000}
latency ms: p50 65.9 · p95 94.7 · p99 114.0
accepted: 40000 bookings x 1 = 40000 places
```

Mientras corre, en Prometheus (ahora sí con `rate`, sobre el último minuto):

| Consulta | Valor medido | Lectura |
|----------|--------------|---------|
| `sum by (outcome) (rate(taquilla_bookings_total[1m]))` | `created` ≈ 300-900/s | Reservas aceptadas por segundo |
| `histogram_quantile(0.95, sum by (le) (rate(taquilla_reserve_duration_seconds_bucket[1m])))` | 0,098 s | p95 de la reserva en `booking` |
| `histogram_quantile(0.99, sum by (le) (rate(http_request_duration_seconds_bucket{route="/bookings"}[1m])))` | 0,193 s | p99 visto desde el `gateway` |
| `sum by (consumer) (rate(taquilla_events_total{outcome="applied"}[1m]))` | `payments` ≈ 19-33/s | Eventos procesados por segundo |
| `taquilla_outbox_pending` | `booking` 52 | Eventos esperando al *relay*: sube bajo carga y vuelve a 0 |

Y aquí aparece lo interesante. `booking` acepta **900 reservas por segundo**, pero `payments` cobra **unas 30 por segundo** (8 cobros a la vez, de unos 225 ms de media). La diferencia se acumula en NATS:

```bash
curl -s 'localhost:8222/jsz?consumers=1' \
  | jq -r '.account_details[].stream_detail[].consumer_detail[] | "\(.name)\tpendientes=\(.num_pending)\ten_curso=\(.num_ack_pending)"'
```

```text
payments        pendientes=38016   en_curso=139
booking         pendientes=0       en_curso=13
tickets         pendientes=0       en_curso=0
notifications   pendientes=0       en_curso=0
```

38.000 cobros en cola. Nada se pierde (JetStream los guarda y el consumidor es duradero), pero a 30 por segundo tardarán veinte minutos, y una reserva sin pagar caduca a los diez. Doce minutos después de la apertura, la base lo confirma:

```text
  status   | count
-----------+-------
 cancelled |  2240      cobro rechazado: plazas devueltas
 expired   |  9500      nadie llegó a cobrarlas en 10 minutos: plazas devueltas
 issued    | 20056      cobradas y con entradas
 pending   |  8707      todavía en la cola de payments
```

Compradores que recibieron un `201` y se quedaron sin entrada porque el cobro no llegó a tiempo. La [consulta de la invariante](05-monitorizacion.md#estado-del-negocio) siguió devolviendo cero filas en todo momento (ni una plaza vendida dos veces, ni una perdida): el sistema es **correcto**, pero le falta **capacidad** en un punto. Y la lección para quien lo opera: **la métrica que avisa es la cola del consumidor, no la latencia HTTP**, que siguió siendo excelente.

`docker stats --no-stream` durante la carga confirma quién trabaja:

```text
NAME                          CPU %     MEM USAGE
taquilla-rs-postgres-1        121.39%   156.2MiB
taquilla-rs-booking-1         49.10%    11.73MiB
taquilla-rs-gateway-1         26.46%    12.14MiB
taquilla-rs-nats-1            14.95%    51.2MiB
taquilla-rs-payments-1        1.88%     5.578MiB
taquilla-rs-tickets-1         1.56%     4.426MiB
taquilla-rs-notifications-1   0.70%     4.23MiB
taquilla-rs-catalog-1         0.24%     2.965MiB
```

PostgreSQL es el recurso más ocupado; los servicios en Rust, juntos, usan menos de un núcleo y menos de 50 MB. Y `payments`, el cuello de botella, está casi ocioso: no le falta CPU, **espera** a su pasarela.

Experimentos a partir de aquí:

1. Sube `PAYMENTS_CONCURRENCY` a 64 en el bloque `payments` de `docker-compose.yml`, `docker compose up -d payments`, y repite. ¿Cuánto baja la cola? ¿Qué le pasa al *pool* de conexiones?
2. Arranca una segunda réplica: `docker compose up -d --scale payments=2` (antes quita su `ports:`, que no pueden compartir dos contenedores). El consumidor duradero reparte los eventos entre las dos.
3. Para `payments` a mitad de la carga (`docker compose stop payments`) y vuelve a arrancarlo. ¿Se pierde algún cobro? ¿Se cobra alguno dos veces? Compruébalo con `select booking_id, count(*) from charges group by 1 having count(*) > 1`.

### Limpiar

```bash
docker compose down -v      # borra también los datos: la próxima vez arranca con el catálogo de ejemplo
```

## Comparar con Java

[`bench/java-catalog`](../../bench/java-catalog) implementa las dos rutas de lectura del catálogo en Spring Boot, con las mismas consultas y el mismo JSON, para repetir la simulación A contra la JVM:

```bash
(cd bench/java-catalog && mvn -q package -DskipTests)
java -Xms256m -Xmx512m -jar bench/java-catalog/target/java-catalog-0.1.0.jar &     # puerto 3100, base bench
oha -z 30s -c 64 'http://127.0.0.1:3100/shows?city=madrid'      # primera pasada: calienta el JIT
oha -z 30s -c 64 'http://127.0.0.1:3100/shows?city=madrid'      # segunda: la que se mide
```

Necesita JDK 21 y Maven. Los resultados y su interpretación están en el [informe de rendimiento](../informe-rendimiento.md#5-comparación-con-java).

## Problemas frecuentes

| Síntoma | Causa | Arreglo |
|---------|-------|---------|
| `opening.sh` se queda parado sin imprimir nada | `booking` no arranca: falta la base `bench`, o el puerto 50051, 8080 o 9091 está ocupado (¿el compose completo en marcha?) | Crea la base; `docker compose stop booking gateway` |
| `target/release/taquilla-booking: No such file` | Falta compilar en `release` | `cargo build --release -p taquilla-booking -p taquilla-gateway` |
| Todo son `404` desde la primera petición en la simulación C | La sesión no está en el inventario de `booking` (publicada sin NATS, o el evento aún no llegó) | Publica el espectáculo con el sistema completo en marcha y espera un segundo |
| Todo son `503` | El `gateway` no alcanza a `booking` | `curl localhost:8080/ready` y `docker compose logs booking` |
| `oha` da `Success rate` bajo con `connection refused` | El servicio no escucha en esa dirección | Comprueba `CATALOG_ADDR` y el puerto |
| `Too many open files` con `-c` alto | Límite de descriptores del shell | `ulimit -n 8192` |
| Los números bailan un 20 % entre ejecuciones | Máquina ocupada o portátil con batería | Cierra programas, enchufa el portátil, repite |
