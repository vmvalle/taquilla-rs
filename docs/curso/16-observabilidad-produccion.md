# 16 · Observabilidad y producción

<!-- course: phase="E · Producción" hours="8-10" summary="Configuración tipada que falla al arrancar, logs JSON con el correlation_id en cada línea, trazas OTLP en Jaeger, métricas Prometheus sin cardinalidad desbocada, sondas /health y /ready honestas, imágenes distroless con cargo-chef y un CI que vigila la cadena de suministro." -->

**Rama:** `feature/m16-observability` · **OpenSpec:** [`m16-observability`](../../openspec/changes/archive/2026-12-10-m16-observability/proposal.md) · **Plan original:** [módulo 16](../plan/16-observabilidad-produccion.md)

## Qué vas a aprender

- Leer la configuración a un `struct` con `serde` y **fallar al arrancar** si falta algo, sin imprimir nunca un secreto.
- Distinguir un **span** de un evento de log, y por qué los campos de un *span* sobreviven a los `.await` sin nada parecido al `ThreadLocal` del MDC.
- Componer el *subscriber* de `tracing` con capas **opcionales** (`Option<Layer>`) en lugar de `Box<dyn Layer>`.
- Exportar trazas por OTLP a Jaeger, y seguir una compra por su `correlation_id` a través de cinco servicios.
- Publicar métricas Prometheus con la *facade* `metrics`, y elegir etiquetas que no hagan explotar la base de series.
- Escribir un `/ready` que diga la verdad y una sonda `--health` dentro del propio binario.
- Construir imágenes mínimas con `cargo-chef` y `distroless`, y vigilar las dependencias con `cargo deny`.

## Puente desde Java

| Java | Rust |
|------|------|
| SLF4J + Logback | `tracing` + `tracing-subscriber` |
| MDC (`ThreadLocal`) | Campos de un *span*; viajan con la tarea, no con el hilo |
| Logstash encoder (JSON) | `fmt::layer().json()` |
| OpenTelemetry Java Agent (automático) | Instrumentación **explícita**: `#[instrument]`, `info_span!` y `tracing-opentelemetry` |
| Micrometer | La *facade* `metrics` + `metrics-exporter-prometheus` |
| Spring Boot Actuator | [`admin::routes`](../../crates/service/src/admin.rs#L30-L37 "pub fn routes") propias: `/health`, `/ready`, `/metrics` |
| `@ConfigurationProperties` + `@Validated` | `#[derive(Deserialize)] struct Config` + `envy` |
| Jib, imagen con JRE (200 MB o más) | `cargo-chef` + `distroless/cc` (unos 55 MB, 9 de ellos el binario) |
| OWASP dependency-check, license-maven-plugin | `cargo deny` |

## Qué significa «listo para producción»

Hasta ahora los servicios funcionan en tu máquina, contigo delante. En producción corren solos, en contenedores, varios a la vez, y cuando algo falla nadie está mirando el terminal. Este capítulo añade lo que hace falta para operar un servicio sin tocar su lógica:

| Pregunta de quien lo opera | Respuesta | Sección |
|----------------------------|-----------|---------|
| ¿Cómo lo configuro sin recompilar? | Variables de entorno leídas a un `struct` | Configuración |
| ¿Qué ha pasado con *esta* compra? | Logs y trazas con un identificador común | Logs y *spans* |
| ¿Cómo va el sistema en conjunto? | Métricas | Métricas |
| ¿Está vivo? ¿Le puedo mandar tráfico? | Sondas de salud | Salud |
| ¿Cómo lo empaqueto y lo arranco? | Imágenes de contenedor | Imágenes |
| ¿Son de fiar mis dependencias? | Auditoría automática | CI ampliado |

### Los tres pilares de la observabilidad

**Observabilidad** es poder saber qué hace un sistema por dentro mirando solo lo que emite. Emite tres tipos de señales, y cada una contesta una pregunta distinta:

| Señal | Qué es | Contesta | Ejemplo | Herramienta aquí |
|-------|--------|----------|---------|------------------|
| **Logs** | Líneas de texto (o JSON) con lo que ocurrió | ¿Qué pasó exactamente en este caso? | `booking reserved, booking_id=…` | `tracing`, a la salida estándar |
| **Métricas** | Números agregados a lo largo del tiempo | ¿Cuánto, con qué frecuencia, cómo de rápido? | 120 reservas/min; el 95 % tarda menos de 40 ms | `metrics` + Prometheus |
| **Trazas** | El recorrido de una petición, con el tiempo de cada tramo | ¿Dónde se fue el tiempo? ¿Por qué servicios pasó? | `gateway` 45 ms → `booking` 38 ms → SQL 30 ms | `tracing` + OpenTelemetry + Jaeger |

```mermaid
flowchart LR
    subgraph svc ["Cada servicio de Taquilla"]
        code["Tu código<br/>tracing::info!, #[instrument],<br/>metrics::counter!"]
    end
    code -->|"logs: texto o JSON"| stdout["Salida estándar<br/>docker logs"]
    code -->|"trazas: OTLP por gRPC"| jaeger["Jaeger :16686<br/>buscar y dibujar trazas"]
    prom["Prometheus :9090<br/>guarda series y responde PromQL"] -->|"cada 5 s lee GET /metrics"| code
```

Fíjate en el sentido de las flechas: los logs y las trazas los **envía** el servicio; las métricas las **viene a buscar** Prometheus (modelo *pull*).

Las herramientas del capítulo:

| Nombre | Qué es | En Java |
|--------|--------|---------|
| `tracing` | La biblioteca de logs y *spans* de Rust; la usan Tokio, Axum, SQLx y Tonic | SLF4J |
| `tracing-subscriber` | Decide qué se hace con lo que emite `tracing`: filtrar, formatear, exportar | Logback |
| OpenTelemetry (OTel) | Un estándar abierto para trazas, métricas y logs; **OTLP** es su protocolo de envío | Lo mismo |
| Jaeger | Un servidor que recibe trazas y las muestra en una web | Lo mismo, o Zipkin |
| Prometheus | Una base de datos de series temporales que recoge métricas por HTTP; **PromQL** es su lenguaje de consulta | Lo mismo |
| `metrics` | La biblioteca con la que el código registra contadores e histogramas | Micrometer |
| Docker | Empaqueta un programa con lo que necesita en una **imagen** y lo ejecuta aislado como **contenedor** | Lo mismo |
| Docker Compose | Arranca varios contenedores descritos en un fichero YAML | Lo mismo |
| `cargo-chef` | Herramienta para que Docker reutilice la compilación de las dependencias | La caché de capas de Jib |
| *distroless* | Imágenes base de Google sin shell ni gestor de paquetes: solo lo mínimo para ejecutar un binario | `distroless/java` |
| `cargo deny` | Revisa las dependencias: vulnerabilidades conocidas, licencias y duplicados | OWASP dependency-check |

### Vocabulario del capítulo

| Término | Qué es |
|---------|--------|
| *Span* (tramo) | Un intervalo con nombre, principio, fin y campos. Los logs emitidos dentro heredan sus campos |
| Traza | Un árbol de *spans* que describe una operación de principio a fin |
| `correlation_id` | Un identificador que acompaña a una compra por todos los servicios, para poder buscarla |
| Contador (*counter*) | Una métrica que solo sube: peticiones atendidas, errores |
| *Gauge* | Una métrica que sube y baja: eventos pendientes en el *outbox* |
| Histograma | Reparte las medidas en intervalos para calcular percentiles: duraciones |
| Percentil (p95) | El valor por debajo del cual queda el 95 % de las medidas. Describe la experiencia de casi todos mejor que la media |
| Cardinalidad | Cuántas combinaciones distintas de etiquetas tiene una métrica. Cada una es una serie que Prometheus guarda |
| Sonda (*probe*) | Una petición periódica del orquestador para saber si el servicio está vivo o listo |
| Orquestador | El sistema que arranca, vigila y reinicia contenedores: Kubernetes, o Docker Compose en pequeño |
| Imagen multietapa | Un `Dockerfile` que compila en una imagen grande y copia solo el resultado a una pequeña |

## Configuración: un `struct`, no un `getenv` disperso

Cada servicio declara lo que necesita en un `struct` y lo lee **una vez**, lo primero de `main`. Mira el de [`catalog`](../../services/catalog/src/main.rs#L31-L44 "struct Config {"): campos con valor por defecto (`#[serde(default = ...)]`), campos opcionales (`Option<Secret>`: sin base, el catálogo vive en memoria) y ninguna lectura de variables en el resto del código.

[`config::from_env`](../../crates/service/src/config.rs#L72-L79 "pub fn from_env") usa el crate `envy`, que es un *deserializador* de `serde` cuya entrada son variables de entorno: el campo `database_url` se lee de `DATABASE_URL`. Como es `serde`, los tipos se validan gratis: `PAYMENTS_TIMEOUT_MS=pronto` no arranca. [`from_iter`](../../crates/service/src/config.rs#L81-L95 "pub fn from_iter") añade dos decisiones propias:

- Un valor **vacío** (`DATABASE_URL=`) cuenta como ausente. Suele ser una variable mal puesta en un `compose`, y es mejor que el servicio se niegue a arrancar a que intente conectarse a la cadena vacía.
- El error nombra la variable en mayúsculas, como la escribe quien despliega: `missing environment variable DATABASE_URL`.

La firma es `fn from_env<T: for<'de> Deserialize<'de>>()`. Ese `for<'de>` es un **límite de rango superior** (*higher-ranked trait bound*): «`T` se puede deserializar desde datos con *cualquier* vida». Hace falta porque las cadenas que lee `envy` viven solo dentro de la función, así que `T` no puede tomar prestado nada de ellas; tiene que poseer sus datos. `serde` le da nombre: `DeserializeOwned`. Java no tiene nada parecido porque no tiene vidas.

[`Secret`](../../crates/service/src/config.rs#L28-L32 "pub struct Secret") es un *newtype* con un [`Debug` escrito a mano](../../crates/service/src/config.rs#L43-L47 "impl std::fmt::Debug for Secret") que imprime `***`. Por eso cada `main` puede hacer `tracing::info!(?config, "starting")` sin miedo: la URL de PostgreSQL con su contraseña y las claves de firma de las entradas salen como `"***"`. Para usarlo hay que llamar a `expose()`, que se ve en una revisión de código.

## Logs y *spans*

Un **evento** de log es un instante («cobro rechazado»). Un **span** es un intervalo con nombre y campos («procesando el evento `812e…` del consumidor `payments`»), que se abre, puede entrar y salir muchas veces, y se cierra. Todo evento emitido dentro de un *span* hereda sus campos.

Los *spans* se anidan. Una reserva en `booking` forma un árbol como este, y cada línea de log que se escriba dentro lleva los campos de todos sus antepasados:

```mermaid
flowchart TB
    grpc["span grpc<br/>correlation_id = demo-0001"] --> reserve["span reserve<br/>session, quantity, booking_id"]
    reserve --> q1["evento de log: «booking reserved»<br/>hereda correlation_id, session, booking_id"]
    reserve --> sql["consultas SQL<br/>dentro del mismo span"]
```

En Java, el MDC guarda el contexto en un `ThreadLocal`. Con código asíncrono eso falla: una tarea de Tokio puede empezar en un hilo, esperar en un `.await` y continuar en otro. En `tracing`, el *span* se ata al **futuro**, no al hilo: `.instrument(span)` lo envuelve para que el *span* entre cada vez que el futuro se sondea y salga cada vez que se suspende. Es lo que hace el consumidor de eventos en [`consumer::run`](../../crates/events/src/consumer.rs#L237-L243 "let span = tracing::info_span!("): un *span* `event` con `consumer`, `subject`, `event_id` y `correlation_id` por cada mensaje, y todo lo que ocurre al procesarlo, en cualquier crate y en cualquier hilo, sale con esos campos.

La otra forma es el atributo [`#[tracing::instrument]`](../../services/booking/src/store.rs#L211-L223 "#[tracing::instrument("), que crea el *span* al entrar en la función. `skip` evita registrar argumentos grandes o sensibles, y un campo declarado vacío (`booking_id`) se rellena después con `Span::current().record(...)`, cuando se conoce.

### Capas opcionales

[`telemetry::init`](../../crates/service/src/telemetry.rs#L38-L81 "pub fn init") monta el *subscriber* con capas: un filtro (`RUST_LOG`), la salida de texto o JSON (`LOG_FORMAT=json`) y, si hay `OTEL_EXPORTER_OTLP_ENDPOINT`, la exportación de trazas. La pieza interesante es esta:

```rust
let json_logs = json.then(|| fmt::layer().json().with_current_span(true));
let text_logs = (!json).then(fmt::layer);
tracing_subscriber::registry().with(filter).with(json_logs).with(text_logs).with(traces).init();
```

`bool::then` devuelve un `Option`, y `tracing-subscriber` implementa `Layer` para `Option<L>` cuando `L: Layer`: `None` es una capa que no hace nada. Así se encienden y apagan capas en tiempo de ejecución sin `Box<dyn Layer>` y sin que el tipo del *subscriber* dependa de la rama: los dos casos tienen el mismo tipo. Es una implementación genérica (*blanket impl*) sobre `Option`, algo que en Java no se puede escribir.

Una línea real del `gateway` con `LOG_FORMAT=json`:

```json
{"timestamp":"2026-12-10T10:56:47.952229Z","level":"INFO",
 "fields":{"message":"finished processing request","latency":"11 ms","status":201},
 "target":"tower_http::trace::on_response",
 "span":{"correlation_id":"demo-m16-0001","method":"POST","uri":"/bookings","name":"request"}}
```

### El `correlation_id` de punta a punta

| Frontera | Cómo viaja | Dónde se recoge |
|----------|-----------|-----------------|
| Cliente → `gateway` (HTTP) | Cabecera `x-correlation-id` (se genera si falta) | *Span* `request` del `TraceLayer` (capítulo 10) |
| `gateway` → `booking` (gRPC) | *Metadata* `x-correlation-id` | *Span* `grpc` de [`booking`](../../services/booking/src/main.rs#L149-L159 "Server::builder()") |
| `booking` → bus | Campo `correlation_id` del `Envelope` (capítulo 14) | *Span* `event` de cada consumidor |
| Consumidor → bus | El consumidor copia el `correlation_id` del evento que procesa | Igual, en el siguiente consumidor |

### Trazas en Jaeger

Con `OTEL_EXPORTER_OTLP_ENDPOINT=http://jaeger:4317`, la capa de `tracing-opentelemetry` convierte cada *span* en un *span* de OpenTelemetry y el exportador OTLP los envía por gRPC, en lotes, a Jaeger. [`Telemetry::shutdown`](../../crates/service/src/telemetry.rs#L28-L35 "pub fn shutdown") vacía el lote pendiente al apagar: sin esa llamada, los últimos *spans* se pierden.

Taquilla no propaga el contexto de traza estándar (`traceparent`) entre servicios, así que en Jaeger cada servicio tiene su propia traza de la compra. Se encuentran todas buscando la etiqueta `correlation_id=demo-m16-0001`. Propagar `traceparent` por HTTP, gRPC y el sobre del evento las uniría en un solo árbol; es un buen ejercicio (ver *Pruébalo tú*).

## Métricas

El crate `metrics` es una *facade*, como SLF4J: el código llama a `metrics::counter!("nombre", "etiqueta" => valor).increment(1)` donde quiera, y el *recorder* instalado por [`prometheus::install`](../../crates/service/src/prometheus.rs#L24-L44 "pub fn install") lo agrega y lo muestra en `/metrics`. Sin *recorder*, las macros no hacen nada; por eso los tests no necesitan configurar nada.

| Métrica | Tipo | Dónde | Responde a |
|---------|------|-------|-----------|
| `http_requests_total{method,route,status}` | contador | [middleware `track`](../../crates/service/src/prometheus.rs#L46-L62 "pub async fn track") | ¿Cuántas peticiones fallan y en qué ruta? |
| `http_request_duration_seconds{method,route}` | histograma | `track` | ¿Cuánto tarda cada ruta (p95)? |
| `taquilla_reserve_duration_seconds` | histograma | [`reserve_tickets`](../../services/booking/src/grpc.rs#L79 "let started = std::time::Instant::now();") | ¿Cuánto tarda reservar? |
| `taquilla_bookings_total{outcome}` | contador | [`outcome`](../../services/booking/src/grpc.rs#L187-L200 "const fn outcome") | ¿Qué porcentaje falla por aforo (`sold_out`)? |
| `taquilla_events_total{consumer,outcome}` | contador | [consumidores](../../crates/events/src/consumer.rs#L315-L320 "taquilla_events_total{consumer, outcome}") | ¿Cuántos eventos se aplican, duplican, reintentan o van a la DLQ? |
| `taquilla_outbox_pending` | *gauge* | [`relay`](../../crates/events/src/outbox.rs#L201-L202 "taquilla_outbox_pending") | ¿Está atascado el *relay*? |
| `taquilla_door_scans_total{result}` | contador | [`validate`](../../services/tickets/src/api.rs#L142 "taquilla_door_scans_total") | ¿Cuántas entradas falsas o repetidas llegan a la puerta? |

Las dos preguntas del plan se responden con PromQL:

```promql
# p95 de la reserva en los últimos 5 minutos
histogram_quantile(0.95, sum(rate(taquilla_reserve_duration_seconds_bucket[5m])) by (le))
# porcentaje de reservas rechazadas por aforo
100 * sum(rate(taquilla_bookings_total{outcome="sold_out"}[5m])) / sum(rate(taquilla_bookings_total[5m]))
```

**Cardinalidad.** Cada combinación distinta de etiquetas es una serie temporal nueva en Prometheus. Por eso `track` usa [`MatchedPath`](https://docs.rs/axum/latest/axum/extract/struct.MatchedPath.html), la **plantilla** de la ruta (`/bookings/{id}/tickets`), y no la ruta con el id dentro, y por eso `outcome` es una función `const fn` que devuelve un `&'static str` de un conjunto cerrado. Un `booking_id` como etiqueta crearía una serie por reserva.

## Salud: `/health`, `/ready` y `--health`

| | `/health` (vida) | `/ready` (disponibilidad) |
|-|------------------|---------------------------|
| Pregunta | ¿El proceso responde? | ¿Puede atender peticiones ahora? |
| Qué comprueba | Nada: si contesta, está vivo | PostgreSQL y NATS |
| Si falla | El orquestador **reinicia** el contenedor | El balanceador **deja de enviarle tráfico**, sin reiniciarlo |
| En Kubernetes | *Liveness probe* | *Readiness probe* |
| En Spring Boot | `/actuator/health/liveness` | `/actuator/health/readiness` |

[`admin`](../../crates/service/src/admin.rs#L1-L7 "//! `/health`, `/ready` and `/metrics`") separa dos preguntas que Kubernetes y Docker hacen por separado:

- `/health`: ¿está vivo el proceso? Siempre 200 mientras pueda responder. Si falla, el orquestador lo **reinicia**.
- `/ready`: ¿puede atender ahora? [`ready`](../../crates/service/src/admin.rs#L39-L64 "async fn ready") hace `select 1` con un segundo de límite y mira el estado de la conexión a NATS. Si algo falla, responde 503 con la lista (`not ready: postgres`), y el balanceador deja de enviarle tráfico **sin** reiniciarlo: reiniciar un servicio porque la base está caída no arregla la base.

Un `/ready` que siempre devuelve 200 es una de las trampas del plan; [este test](../../crates/service/src/admin.rs#L123-L139 "async fn an_unreachable_database_is_not_ready") lo comprueba con un *pool* que apunta a un puerto donde no escucha nadie.

Los servicios HTTP (`catalog`, `gateway`, `tickets`) montan estas rutas en su propio `Router`. Los que no sirven HTTP (`booking` es gRPC; `payments` y `notifications` solo consumen) arrancan un servidor aparte con [`admin::serve`](../../crates/service/src/admin.rs#L73-L94 "pub async fn serve") en `ADMIN_ADDR`. Su parámetro `shutdown: impl Future<Output = ()> + Send + 'static` acepta cualquier futuro; los `main` le pasan `token.clone().cancelled_owned()`, que es `'static` porque posee su copia del *token*.

La imagen final no tiene shell, ni `curl`, ni `wget`. El *healthcheck* de Docker ejecuta el propio binario con `--health`: [`probe::exit_if_health_check`](../../crates/service/src/probe.rs#L52-L68 "pub async fn exit_if_health_check"), lo primero de `main`, pide `/ready` con una petición HTTP/1.0 escrita a mano sobre un `TcpStream` y termina con 0 o 1. `booking` usa el protocolo de salud estándar de gRPC (capítulo 13).

## Imágenes con `cargo-chef` y `distroless`

Una **imagen** de Docker se construye por capas, y Docker reutiliza una capa si nada de lo que la produce ha cambiado. Compilar las dependencias de Taquilla lleva minutos; compilar nuestro código, segundos. El truco es que sean capas distintas. `cargo-chef` lo consigue separando «qué dependencias hay» de «cuál es nuestro código»:

```mermaid
flowchart LR
    subgraph planner ["1 · planner"]
        src1["Todos los Cargo.toml<br/>y el Cargo.lock"] --> recipe["recipe.json<br/>solo las dependencias"]
    end
    subgraph builder ["2 · builder (imagen de 2,4 GB)"]
        recipe --> cook["cargo chef cook<br/>compila dependencias<br/><b>capa reutilizable</b>"]
        cook --> build["cargo build --release<br/>compila nuestro código"]
    end
    subgraph runtime ["3 · runtime (distroless, unos 55 MB)"]
        build -->|"copia un binario"| bin["/usr/local/bin/service<br/>sin shell ni compilador"]
    end
```

El [`Dockerfile`](../../Dockerfile) tiene tres etapas útiles:

1. **planner**: `cargo chef prepare` reduce el proyecto a `recipe.json`, el grafo de dependencias sin nuestro código. Solo cambia si cambia un `Cargo.toml` o el `Cargo.lock`.
2. **builder**: `cargo chef cook` compila las dependencias de la receta (la capa cara, que Docker reutiliza mientras la receta no cambie); después copia el código y compila los **seis** binarios de una vez con `SQLX_OFFLINE=true` y `protoc`. `SERVICE` no se declara hasta la última etapa, así que esta capa es idéntica para los seis servicios y se construye una sola vez.
3. **runtime**: `gcr.io/distroless/cc-debian13:nonroot`, con glibc, `libgcc` y certificados, sin shell ni gestor de paquetes, y con el usuario 65532. Copia un binario.

| Imagen | Tamaño |
|--------|--------|
| `cargo-chef` (Rust 1.100.1, Debian 13), la etapa de compilación | 2,36 GB |
| `distroless/cc-debian13:nonroot`, la base | 43 MB |
| `taquilla-booking` (la más grande) | 56 MB |
| `taquilla-gateway` (la más pequeña) | 52 MB |

El binario de `booking` ocupa 9 MB con el perfil `release` del workspace (`lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`). Menos superficie también es más seguridad: en la imagen no hay nada que un atacante pueda usar aparte del binario.

Dos detalles que se aprenden por las malas, y que el [`.dockerignore`](../../.dockerignore) resuelve: sin excluir `target/`, el contexto de compilación son gigas; y si `rust-toolchain.toml` entra en la imagen, `rustup` busca el canal `stable` que pide el fichero, no lo encuentra (la imagen trae la versión `1.100.1` con su número como nombre) e intenta descargarlo en cada construcción; y si `stable` ya no es la 1.100.1, el código se compila con otro compilador que la capa de dependencias, que deja de servir.

## Todo con un comando

El [`docker-compose.yml`](../../docker-compose.yml) arranca PostgreSQL, NATS, los seis servicios, Prometheus (con [esta configuración](../../deploy/prometheus.yml)) y Jaeger. Usa anclas de YAML (`x-service: &service` y `<<: *service`) para no repetir el entorno común. `depends_on` con `condition: service_healthy` hace que los servicios esperen a la base y al bus, y el `gateway` a `booking`. `TICKETS_KEYS` lleva una clave de desarrollo que se puede sustituir desde el entorno; en producción vendría de un gestor de secretos.

### La prueba manual

```bash
docker compose up -d --build
curl -s -X POST localhost:8080/bookings -H 'content-type: application/json' \
     -H 'idempotency-key: m16-demo-1' -H 'x-correlation-id: demo-m16-0001' \
     -d '{"session_id": "9c3d2b7a-0000-4000-8000-000000000002", "quantity": 2}'
for s in gateway booking payments tickets notifications; do
  echo "$s: $(docker compose logs --no-log-prefix $s | grep -c demo-m16-0001)"
done
```

El resultado al escribir este capítulo: el `correlation_id` aparece en los cinco servicios (gateway 1 línea, booking 3, payments 1, tickets 2, notifications 2), la reserva termina `issued`, Prometheus ve los seis destinos `up`, `taquilla_events_total` cuenta un `applied` por consumidor (dos en `booking`: el pago y la emisión) y Jaeger encuentra trazas de los cinco servicios con esa etiqueta (tres en `booking`: la llamada gRPC, con el *span* `reserve` dentro, y los dos eventos). Con PostgreSQL parado, `catalog` respondió `503 not ready: postgres` en `/ready` y `200 ok` en `/health`.

## CI ampliado

Dos *jobs* nuevos en el [CI](../../.github/workflows/ci.yml):

- **`deny`**: `cargo deny check` con [`deny.toml`](../../deny.toml). Falla si una dependencia tiene un aviso de RustSec, una licencia fuera de la lista permitida o viene de un registro o repositorio git desconocido. Todas las crates del workspace son `publish = false` (heredado de `[workspace.package]`), y por eso sus dependencias por ruta no cuentan como comodines (`allow-wildcard-paths`).
- **`images`**: construye las seis imágenes y escribe su tamaño en el resumen de la ejecución. Es informativo: no bloquea el *merge*.

No hizo falta provocar un fallo para comprobar que `deny` bloquea: la primera ejecución en el CI falló sola, con dos avisos reales.

- **RUSTSEC-2026-0543**: `chrono` no tiene mantenimiento, y ninguna versión lo arregla. Lo usan el dominio y SQLx. No es una vulnerabilidad, pero sí deuda: cambiarlo por `jiff` toca el dominio, las consultas y los DTO.
- **RUSTSEC-2026-0620**: un error aritmético en el *backend* AVX-512 de `curve25519-dalek`, que llega por `async-nats` → `nkeys` → `ed25519-dalek` (NATS firma con claves Ed25519). En la versión 4.x ese *backend* solo existe compilando con *nightly*; Taquilla compila con *stable*, así que ese código no está en el binario.

Ignorar un aviso no es esconderlo: cada excepción va en `deny.toml` con su identificador y su **razón**, se revisa en el código como cualquier cambio, y `cargo deny` avisa si un `ignore` deja de hacer falta. Lo que sí sería deuda es ignorar el *job* entero.

## Así evolucionó

- `init_tracing` y `bus::connect_from_env` desaparecen: los sustituyen `telemetry::init` y [`bus::connect_optional`](../../crates/events/src/bus.rs#L117-L134 "pub async fn connect_optional"), que recibe la URL de la configuración en lugar de leer el entorno.
- `consumer::run` separa el procesamiento de cada mensaje en `settle`, para envolverlo en el *span*.
- `outbox::pending` cuenta lo que falta por publicar, para el *gauge*.
- `tickets` gana `/health` en su `Router`, y `gateway` deja de esperar solo Ctrl+C: ahora también `SIGTERM`, que es lo que envía `docker stop`.
- Todos los `main` leen un `struct Config`.

## Pruébalo tú

> [!TIP]
> La [guía de monitorización](../guia/05-monitorizacion.md) recoge, paso a paso, cómo usar todo lo de este capítulo: consultas de Prometheus listas para copiar, búsquedas en Jaeger, las colas de NATS y las consultas de PostgreSQL.

```bash
git switch feature/m16-observability
docker compose up -d --build            # la primera vez tarda: compila las dependencias
open http://localhost:16686             # Jaeger: servicio "payments", etiqueta correlation_id=...
open http://localhost:9090              # Prometheus: prueba taquilla_outbox_pending
curl -s localhost:9091/metrics | grep taquilla_
cargo run -p taquilla-payments          # sin DATABASE_URL: ¿qué dice?
```

Experimentos:

1. Para `payments` y haz tres reservas. `taquilla_outbox_pending` de `booking` **no** crece: el *relay* publica en NATS, que guarda los mensajes. ¿Qué métrica de NATS (puerto 8222, `/jsz?consumers=1`) sí lo muestra?
2. Añade `booking_id` como etiqueta de `taquilla_bookings_total`, haz cien reservas y cuenta las series en `/metrics`. Quítala.
3. Cambia `LOG_FORMAT` a texto en un servicio del `compose` y compara lo fácil que es filtrar por `correlation_id` con `jq` en cada formato.
4. Propaga `traceparent`: inyecta el contexto en la cabecera gRPC desde el `gateway` con `opentelemetry::global::get_text_map_propagator` y extráelo en `booking` con `Span::set_parent`. ¿Cuántas trazas ves ahora en Jaeger por compra?
5. Mete `rust-toolchain.toml` en el contexto de Docker (quítalo de `.dockerignore`) y reconstruye tras cambiar un `.rs`. ¿Qué capa deja de reutilizarse?

## Comprueba lo que sabes

```quiz
? ¿Por qué los campos de un span sobreviven a un `.await` que continúa en otro hilo?
- [ ] Porque `tracing` copia el MDC entre hilos
- [x] Porque el span está atado al futuro con `.instrument`, no al hilo
- [ ] Porque Tokio ejecuta cada tarea siempre en el mismo hilo
> `Instrumented` entra en el span cada vez que se sondea el futuro y sale cuando se suspende, esté en el hilo que esté.

? ¿Qué devuelve `/ready` si PostgreSQL no responde?
- [ ] 200, porque el proceso está vivo
- [x] 503, y el orquestador deja de enviarle tráfico sin reiniciarlo
- [ ] 500, y el orquestador lo reinicia
> Vivo y listo son preguntas distintas. Reiniciar el servicio no arregla la base.

? ¿Qué etiqueta es un error en una métrica?
- [ ] `route="/bookings/{id}"`
- [ ] `outcome="sold_out"`
- [x] `booking_id="9303a872-…"`
> Cada valor distinto crea una serie temporal. Un id por reserva hace crecer Prometheus sin límite.

? ¿Por qué la etapa `builder` no declara `ARG SERVICE`?
- [ ] Porque Docker no admite argumentos en etapas intermedias
- [x] Para que su capa sea idéntica para los seis servicios y se construya una sola vez
- [ ] Porque `cargo` no lee variables de entorno
> Un `ARG` usado en una etapa forma parte de la clave de caché de sus capas.

? ¿Qué significa `T: for<'de> Deserialize<'de>`?
- [ ] Que `T` se deserializa con la vida `'static`
- [x] Que `T` se puede deserializar desde datos de cualquier vida, así que no toma nada prestado de ellos
- [ ] Que `T` implementa `Deserialize` dos veces
> Es un límite de rango superior; `serde` lo llama `DeserializeOwned`.
```

## Autoevaluación

- [ ] Sé explicar qué es un *span* y en qué se diferencia de un evento de log.
- [ ] Puedo responder con las métricas a «¿cuánto tarda reservar y qué porcentaje falla por aforo?».
- [ ] La aplicación falla al arrancar con un mensaje claro si falta una variable de configuración.
- [ ] Ningún secreto ni dato personal aparece en logs o imágenes.
- [ ] Sé por qué una imagen de varias etapas es más pequeña y más segura.

## Trampas habituales

- Logs en texto libre que hay que «parsear con grep»: usa campos estructurados.
- Etiquetas de métricas de cardinalidad ilimitada.
- Compilar sin `SQLX_OFFLINE` o sin `protoc` dentro de Docker.
- Un `/ready` que siempre devuelve 200, o un `/health` que comprueba la base (y reinicia servicios sanos).
- Olvidar `Telemetry::shutdown`: los últimos *spans* nunca llegan a Jaeger.
- `#[derive(Debug)]` en la configuración con la contraseña dentro.

## Para profundizar

- [`tracing`](https://docs.rs/tracing), [`tracing-subscriber`](https://docs.rs/tracing-subscriber) y [`tracing-opentelemetry`](https://docs.rs/tracing-opentelemetry).
- [OpenTelemetry para Rust](https://opentelemetry.io/docs/languages/rust/) y [Jaeger v2](https://www.jaegertracing.io/docs/latest/).
- [`metrics`](https://docs.rs/metrics) y [buenas prácticas de nombres en Prometheus](https://prometheus.io/docs/practices/naming/).
- [cargo-chef](https://github.com/LukeMathWalker/cargo-chef), [distroless](https://github.com/GoogleContainerTools/distroless) y [cargo-deny](https://embarkstudios.github.io/cargo-deny/).
- [Límites de rango superior](https://doc.rust-lang.org/nomicon/hrtb.html) en el Rustonomicon.
- *Zero To Production in Rust*, capítulos de telemetría y despliegue; *Effective Rust*, ítems 29 y 32.

---

Anterior: [15 · Saga y servicios consumidores](15-saga-servicios.md) · [Índice](README.md) · Siguiente: [17 · Rendimiento y cierre](17-rendimiento-cierre.md)
