# Informe de rendimiento

Módulo 17 · 10 de diciembre de 2026 · Rama `feature/m17-performance`

**Resumen.** El lenguaje se nota sobre todo en memoria, arranque, tamaño de imagen y cola de latencias: el `catalog` en Rust arranca en 40 ms con 9 MB, frente a 3 s y 213 MB de Spring Boot. En peticiones por segundo **no** gana Rust: el listado lo limita PostgreSQL, y la versión Java sirvió un 13 % más, a cambio de un p99 2,6 veces peor y un 50 % más de CPU por petición. El mayor salto del módulo no vino del compilador, sino de quitar una ida y vuelta a la base que SQLx hace por defecto (+17 %).

## Cómo se midió

- **Máquina:** un contenedor Linux con 4 vCPU compartidas y 16 GB, donde corren a la vez el servicio, PostgreSQL 17 (Docker) y el generador de carga. Las vCPU son compartidas: criterion vio derivas de hasta un 30 % entre ejecuciones sin cambios de código, así que solo cuentan las diferencias grandes o las medidas A/B en el mismo proceso.
- **Datos:** base `bench` con 2.000 espectáculos en 8 ciudades y 3 sesiones cada uno ([`bench/load/seed.sql`](../bench/load/seed.sql)).
- **Carga:** [`oha`](https://github.com/hatoo/oha) con 64 conexiones, 30 s de calentamiento y 30 s medidos (ver [Reproducirlo](#reproducirlo)). La CPU del servicio se lee de `/proc/<pid>/stat` y la de PostgreSQL con `docker stats`.
- **Rust:** `taquilla-catalog` con el perfil `release` del workspace y `RUST_LOG=warn`.
- **Java:** [`bench/java-catalog`](../bench/java-catalog), Spring Boot 4.2.0 sobre Java 21, Tomcat con hilos virtuales, `JdbcTemplate` y HikariCP; `-Xms256m -Xmx512m`, G1. Las mismas consultas SQL, el mismo JSON y el mismo tamaño de *pool* (10).

## 1. Micro-benchmarks (criterion)

[`crates/domain/benches/domain.rs`](../crates/domain/benches/domain.rs), mediana de criterion:

| Benchmark | Tiempo |
|-----------|--------|
| `query/parse` («noche de jazz city:Madrid kind:concert») | 90-118 ns |
| `query/parse_to_filter` | 140-176 ns |
| `search/city/10000` | 14-19 µs |
| `search/all/10000` (tipo, ciudad y texto) | 12-15 µs |
| `pricing/static` (genérico, despacho estático) | 8,7 ns |
| `pricing/dynamic` (`HashMap` + `Box<dyn PricingPolicy>`) | 27-30 ns |

Los intervalos son los de varias ejecuciones: el ruido de la máquina. La diferencia de precios es de un factor 3, y no la explica la llamada virtual (unos pocos ns) sino la búsqueda en el `HashMap` con SipHash.

### La optimización: `memmem::Finder`

`Catalog::search` buscaba el texto con `str::contains`, que prepara un buscador de subcadenas **en cada llamada**: una vez por espectáculo. Con `memchr::memmem::Finder` se prepara una vez por búsqueda y recorre los títulos con SIMD.

| Benchmark | Antes (`contains`) | Después (`Finder`) | Cambio |
|-----------|-------------------|--------------------|--------|
| `search/text/1000` | 16,7 µs | 9,4 µs | −44 % |
| `search/text/10000` | 160 µs | 84 µs | −48 % |
| `substring/*` (A/B en el mismo proceso, 3 ejecuciones) | 135-147 µs | 78-85 µs | 1,75x |

El grupo `substring` existe porque la comparación antes/después con `--save-baseline` mezclaba la mejora con la deriva de la máquina: ejecutar las dos variantes en el mismo proceso, una tras otra, hace que el ruido les afecte por igual.

## 2. Perfil de compilación

`catalog` compilado desde cero con tres perfiles y medido con la misma carga (`/shows?city=madrid`):

| Perfil | Compilación | Binario | Peticiones/s | p99 | RSS bajo carga |
|--------|-------------|---------|--------------|-----|----------------|
| `release` por defecto (sin LTO, 16 *codegen units*, `unwind`, sin `strip`) | 134 s | 25,9 MB | 1.358 | 62 ms | 19,0 MB |
| LTO `thin`, 1 *codegen unit*, `abort`, `strip` | 129 s | 9,4 MB | 1.480 | 56 ms | 15,6 MB |
| LTO `fat` (el del workspace) | 166 s | 8,2 MB | 1.500 | 57 ms | 15,9 MB |

El perfil ajustado reduce el binario a un tercio y sube un 10 % el rendimiento; entre `thin` y `fat` la diferencia de rendimiento está dentro del ruido y `fat` tarda un 30 % más en compilar. Con un servicio que espera a la base, el perfil importa menos que el diseño de las consultas.

## 3. Flamegraph de `catalog`

[`flamegraph-catalog.svg`](rendimiento/flamegraph-catalog.svg), con [`examples/profile.rs`](../services/catalog/examples/profile.rs) (muestreo de `pprof` a 999 Hz durante 25 s de carga sobre `/shows?city=madrid`; ábrelo en el navegador para hacer zoom).

**El punto caliente más ancho de nuestro código** es decodificar la columna `layout` de cada sesión (`Json<Capacity>`): un 19 % de las muestras, dentro del 44 % que ocupa leer las sesiones. Y el listado **no usa** esa columna: `ShowDto` solo necesita cuántas sesiones hay y cuándo es la primera. Le siguen la serialización de la respuesta (7 %) y la devolución de conexiones al *pool* (entre un 4 y un 9 %, según la captura). El resto es Hyper, Tower y Tokio.

Pero el servicio usó 0,8 núcleos y PostgreSQL 1,5: el cuello de botella es la base. Una consulta de resumen (`count(*)`, `min(starts_at)` agrupados por espectáculo) quitaría ese 19 % de CPU y además transferiría menos datos; queda propuesta en la [retrospectiva](retrospectiva.md).

### Lo que el flamegraph no dice, y la base sí

La devolución de conexiones al *pool* apuntó a SQLx: hace un `ping` (una ida y vuelta a PostgreSQL) **cada vez que una conexión vuelve al *pool*** y, con la opción por defecto `test_before_acquire(true)`, otro **cada vez que sale**. El listado hace tres consultas, así que eran seis viajes de más. HikariCP solo valida una conexión que lleva más de 500 ms sin usarse.

| `catalog` (Rust) | Peticiones/s | p50 | p95 | p99 |
|------------------|--------------|-----|-----|-----|
| `test_before_acquire(true)` (por defecto) | 1.448 | 43,9 ms | 51,9 ms | 57,9 ms |
| `test_before_acquire(false)` | 1.697 | 37,5 ms | 45,2 ms | 49,7 ms |

Un 17 % más con una línea, que se aplicó en los tres sitios donde se abre un *pool* (`catalog`, `booking` y `taquilla-service`). El riesgo de no probar la conexión al sacarla es recibir una que la red cortó mientras estaba ociosa; el `ping` al devolverla y el `idle_timeout` de 10 minutos lo acotan.

## 4. Prueba de carga del flujo de reserva

[`bench/load/opening.sh`](../bench/load/opening.sh) arranca `booking` y `gateway` sobre la base `bench` y lanza [`opening.py`](../bench/load/opening.py): compradores concurrentes (64 hilos), cada uno con su clave de idempotencia, contra la misma sesión. Después compara con la base.

| Escenario | Estrategia | Aceptadas | Rechazadas (409) | `sold` en la base | p99 |
|-----------|-----------|-----------|------------------|-------------------|-----|
| 1.000 compradores de 1 entrada, 100 plazas | `atomic` | 100 | 900 | 100 | 246 ms |
| 3.000 compradores de 2 entradas, 1.000 plazas | `atomic` | 500 | 2.500 | 1.000 | 126 ms |
| Igual | `pessimistic` | 500 | 2.500 | 1.000 | 165 ms |
| Igual | `optimistic` | 500 | 2.500 | 1.000 | 168 ms |

**Aceptadas = aforo** en todos los casos: ni una plaza de más ni una de menos. El generador en Python llega a unas 1.300 peticiones/s; mide corrección bajo contención, no el máximo del *gateway*. Las latencias del primer escenario están infladas porque se midió mientras compilaba otra cosa en la misma máquina.

## 5. Comparación con Java

Mismo PostgreSQL, mismos datos, mismas consultas, *pool* de 10, 64 conexiones, tras 30 s de calentamiento (la JVM compila con el JIT lo que más se ejecuta):

| Métrica | Rust (Axum + SQLx) | Java (Spring Boot 4.2, hilos virtuales) |
|---------|--------------------|------------------------------------------|
| Arranque hasta `/health` | **36-40 ms** | 2,6-3,1 s |
| Memoria en reposo (RSS) | **9 MB** | 213-222 MB |
| Memoria bajo carga (RSS) | **14-16 MB** | 378-410 MB |
| Listado: peticiones/s | 1.697 | **1.911-1.928** |
| Listado: p50 / p95 / p99 | 37,5 / **45,2** / **49,7** ms | **25,0** / 86,2 / 128,9 ms |
| Listado: CPU del servicio por petición | **0,49 ms** | 0,65 ms |
| Detalle: peticiones/s | **4.399** | 4.162 |
| Detalle: p50 / p95 / p99 | 14,3 / **18,5** / **21,9** ms | **12,0** / 38,5 / 57,3 ms |
| Detalle: CPU del servicio en 30 s | **22 s** | 36 s |
| Imagen Docker | **56 MB** (`distroless`) | ~480 MB (`eclipse-temurin:21-jre`, 457 MB, más el *jar* de 23 MB) |
| Código | Servicio completo: lectura, escritura, eventos, validación | 148 líneas, solo las dos rutas de lectura |

**Interpretación.**

- PostgreSQL usó 1,4-1,6 núcleos en todas las pruebas: con un *pool* de 10, el rendimiento lo marca cuánto tiempo ocupa cada petición sus conexiones, no el lenguaje. Java las ocupa menos por petición en el listado (sin `ping` al devolverlas) y por eso sirve más; en el detalle, con menos consultas, Rust queda por delante.
- La mediana de Java es mejor y su cola, mucho peor: el p99 del listado es 2,6 veces el de Rust. Con hilos virtuales, las 64 peticiones esperan a 10 conexiones sin orden de llegada garantizado, y se suman las pausas del recolector. Es una explicación probable, no medida: habría que perfilar la JVM (JFR) para confirmarla.
- Rust gasta entre un 24 y un 42 % menos de CPU por petición, y unas 25 veces menos memoria. En un clúster, eso son más réplicas por nodo, y en un servicio con picos (la apertura de venta) un arranque de 40 ms permite escalar en segundos.

**Lo que no midió esta comparación.**

- Una sola ejecución por configuración, en una máquina compartida y con el generador de carga en las mismas 4 vCPU. Las diferencias de menos de un 10-15 % no son concluyentes.
- La JVM no se afinó más allá del *heap* y G1: ni CDS ni AOT (Project Leyden), ni GraalVM Native Image, que cambiarían el arranque y la memoria.
- La versión Java solo implementa la lectura; no hay publicación, *outbox* ni validación de dominio, así que no compara el coste de desarrollo del servicio completo.
- Ni la red ni el disco: todo es local y los datos caben en memoria.

## 6. Revisión posterior

Una revisión de todo el código Rust repitió las medidas en otra máquina (4 vCPU, misma base `bench`, `oha` con 64 conexiones durante 20 s tras 8 s de calentamiento) y aplicó tres cambios. «Antes» es `develop` justo antes del cambio (código de la 1.3.0) compilado y medido en esa misma máquina; no se compara con las cifras de las secciones anteriores.

| Medida | Antes | Después |
|--------|-------|---------|
| Listado `/shows?city=madrid`: peticiones/s (2 ejecuciones) | 2.266-2.375 | 4.139-4.336 |
| Listado: p50 / p99 | 26 ms / 38-45 ms | 14-15 ms / 22 ms |
| Listado: CPU del servicio por petición | 0,36 ms | 0,18 ms |
| Saga: 200 reservas hasta 200 filas en `charges` | 47,4 s | 6,5 s |
| Apertura de venta, 3.000 reservas aceptadas: peticiones/s (2 ejecuciones) | 832-852 | 701-850 |
| Serializar un evento para el *outbox* | 1,2 µs | 0,6 µs |

1. **Consulta de resumen del listado.** `search` devuelve `ShowSummary` con `count(*)` y `min(starts_at)` por espectáculo: dos consultas por petición en lugar de tres y sin la columna `layout`. Es el punto caliente de la sección 3. El [*flamegraph*](rendimiento/flamegraph-catalog.svg) guardado es el de antes del cambio.
2. **Consumidor concurrente en `payments`.** El consumidor atendía un mensaje cada vez y cada cobro espera a la pasarela simulada (50-400 ms): unos 4 cobros por segundo. Con `PAYMENTS_CONCURRENCY=8`, unos 30. «Antes» se midió dos veces, con la máquina ocupada y en reposo (47,4 y 47,5 s): el límite era la espera, no la CPU.
3. **JSON del *outbox* sin `serde_json::Value`.** Medido en un bucle de un millón de eventos. No cambia ninguna medida de punta a punta: la apertura de venta queda igual dentro del ruido (la segunda ejecución de «después» fue la más lenta de las cuatro).

**Revisado y sin cambios**, porque no se pudo medir una mejora o porque el coste en claridad no la justifica:

- **Idas y vueltas de una reserva.** Son seis (clave de idempotencia, `BEGIN`, tomar plazas, insertar la reserva, *outbox*, `COMMIT`). Se podrían juntar dos en una sentencia con CTE, a costa de mezclar las tres estrategias del capítulo 12 con el *outbox*. El límite de la apertura de venta es el bloqueo de la fila de la sesión, no esas idas y vueltas.
- **El relay publica de uno en uno** y espera la confirmación de JetStream antes del siguiente. Enviar el lote y esperar después sería más rápido, pero un fallo a mitad dejaría eventos posteriores publicados antes que uno anterior, y el relay promete lo contrario.
- **Etiquetas de métricas.** `prometheus::track` crea varios `String` pequeños por petición (método, ruta y estado). No se midió por separado: son nanosegundos frente a los milisegundos de cada consulta.
- **Perfil `release`.** Ya usa LTO `fat`, una unidad de compilación y `panic = "abort"`. Quedarían PGO o un asignador como `mimalloc`; no se probaron porque en todas las medidas el límite fue la base o una espera.

## 7. Conclusiones

1. **Medir antes de optimizar.** La mejora más grande (+17 %) salió de leer el código de una dependencia tras ver el *flamegraph*, no de microoptimizar.
2. **El lenguaje no arregla el diseño de las consultas.** Casi el 20 % de la CPU del listado decodificaba datos que se tiraban, y la base usaba el doble de CPU que el servicio. Arreglar la consulta (sección 6) dio un 80 % más de rendimiento; ninguna optimización de código Rust se acercó a eso.
3. **Donde Rust gana sin discusión** es en recursos: memoria, arranque, tamaño de imagen y estabilidad de la latencia (sin JIT que calentar ni recolector). Para un servicio que escala con la demanda o que corre en muchas réplicas, eso es dinero.
4. **Donde Java sigue siendo razonable:** un servicio CRUD limitado por la base y con un equipo que ya domina Spring. La diferencia de rendimiento no justifica por sí sola una reescritura.

## Reproducirlo

```bash
docker compose up -d postgres
docker compose exec -T postgres psql -U taquilla -c "create database bench"
sqlx migrate run --database-url postgres://taquilla:taquilla@localhost:5432/bench
docker compose exec -T postgres psql -q -U taquilla -d bench < bench/load/seed.sql

cargo bench -p taquilla-domain --bench domain             # micro-benchmarks
cargo build --release -p taquilla-catalog -p taquilla-booking -p taquilla-gateway
DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/bench RUST_LOG=warn target/release/taquilla-catalog &
oha -z 30s -c 64 'http://127.0.0.1:3000/shows?city=madrid'

(cd bench/java-catalog && mvn -q package -DskipTests)
java -Xms256m -Xmx512m -jar bench/java-catalog/target/java-catalog-0.1.0.jar &   # puerto 3100
oha -z 30s -c 64 'http://127.0.0.1:3100/shows?city=madrid'

bench/load/opening.sh 1000 1 100                          # aceptadas = aforo
```
