# Mapa de tecnologías

Anexo de referencia. Taquilla usa una treintena de bibliotecas y herramientas, y en Rust casi todas son crates pequeños con un nombre que no dice mucho. Esta página explica **qué es cada una, para qué la usa Taquilla y a qué se parece en Java**, y enlaza al capítulo que la introduce. Si en un capítulo aparece un nombre que no reconoces, búscalo aquí.

## Cómo encajan

En Java, un *framework* como Spring Boot trae casi todo decidido. En Rust el ecosistema es de piezas pequeñas que se combinan, y casi todas las de un servicio web se apoyan en la misma base: el runtime asíncrono **Tokio**.

```mermaid
flowchart TB
    subgraph app ["Tu servicio"]
        handlers["Handlers, repositorios y consumidores"]
    end
    subgraph libs ["Bibliotecas que usas directamente"]
        axum["Axum<br/>REST"]
        tonic["Tonic<br/>gRPC"]
        sqlx["SQLx<br/>PostgreSQL"]
        nats["async-nats<br/>NATS JetStream"]
    end
    subgraph base ["Lo que hay debajo"]
        tower["Tower<br/>middleware"]
        hyper["Hyper<br/>HTTP/1.1 y HTTP/2"]
        tokio["Tokio<br/>runtime asíncrono, red y temporizadores"]
    end
    subgraph cross ["En todas las capas"]
        serde["serde<br/>serialización"]
        tracing["tracing<br/>logs y trazas"]
    end
    handlers --> axum & tonic & sqlx & nats
    axum --> tower
    tonic --> tower
    tower --> hyper --> tokio
    sqlx --> tokio
    nats --> tokio
```

Y fuera del proceso, la infraestructura con la que hablan los servicios:

```mermaid
flowchart LR
    services["Servicios de Taquilla"] -->|"SQL"| pg[("PostgreSQL<br/>datos")]
    services <-->|"eventos"| nats[["NATS JetStream<br/>bus de mensajes"]]
    services -->|"trazas OTLP"| jaeger["Jaeger<br/>trazas"]
    prometheus["Prometheus<br/>métricas"] -->|"lee /metrics"| services
    compose["Docker Compose"] -. "arranca todo" .-> services
```

## El lenguaje y sus herramientas

| Nombre | Qué es | Para qué en Taquilla | En Java | Capítulo |
|--------|--------|----------------------|---------|----------|
| `rustup` | Instalador y gestor de versiones de Rust | Instala el toolchain que fija `rust-toolchain.toml` | SDKMAN! | [01](01-entorno-cargo.md) |
| `rustc` | El compilador | Lo lanza Cargo | `javac` | [01](01-entorno-cargo.md) |
| Cargo | Compila, prueba, documenta y gestiona dependencias | Todo el trabajo diario | Maven, Gradle | [01](01-entorno-cargo.md) |
| crates.io | Registro público de paquetes | De ahí salen las dependencias | Maven Central | [01](01-entorno-cargo.md) |
| docs.rs | Documentación generada de cada crate publicado | Consultar cualquier dependencia | javadoc.io | [01](01-entorno-cargo.md) |
| `rustfmt` | Formateador oficial (`cargo fmt`) | Formato único, comprobado en CI | google-java-format | [01](01-entorno-cargo.md), [07](07-modulos-tests.md) |
| Clippy | Analizador estático (`cargo clippy`) | *Lints* estrictos como errores en CI | SpotBugs, Checkstyle, Sonar | [01](01-entorno-cargo.md), [07](07-modulos-tests.md) |
| `rustdoc` | Generador de documentación (`cargo doc`) | Documentación con ejemplos que se compilan | Javadoc | [07](07-modulos-tests.md) |
| rust-analyzer | Servidor de lenguaje para el editor | Autocompletado y errores mientras escribes | El motor de IntelliJ | [01](01-entorno-cargo.md) |
| Rust Playground | Web para ejecutar Rust sin instalar nada | El botón ▶ de los ejemplos | JShell en línea | [00](00-fundamentos.md) |

## Bibliotecas de uso general

| Crate | Qué es | Para qué en Taquilla | En Java | Capítulo |
|-------|--------|----------------------|---------|----------|
| `serde` | Serialización y deserialización genérica | Dar forma al JSON del dominio, los DTO, los eventos y la configuración | Jackson | [06](06-colecciones-serde.md) |
| `serde_json` | El formato JSON para serde | Leer `seed.json`, API REST, eventos | Jackson (módulo JSON) | [06](06-colecciones-serde.md) |
| `thiserror` | Genera tipos de error con sus mensajes y conversiones | `BookingError` y los demás errores de bibliotecas | Escribir clases de excepción | [04](04-errores.md) |
| `anyhow` | Un error que acepta cualquier otro y añade contexto | El `main` de los servicios y los ejemplos | `throws Exception` con mensajes encadenados | [04](04-errores.md) |
| `chrono` | Fechas y horas | Sesiones, caducidad de reservas | `java.time` | [03](03-structs-enums-dominio.md) |
| `uuid` | Identificadores UUID | `ShowId`, `SessionId`, `BookingId` | `java.util.UUID` | [05](05-traits-genericos.md) |
| `proptest` | Tests de propiedades con entradas aleatorias | Invariantes de los precios | jqwik | [05](05-traits-genericos.md) |
| `memchr` | Búsqueda de bytes y subcadenas con SIMD | Acelerar la búsqueda del catálogo | — | [17](17-rendimiento-cierre.md) |

## Asíncrono

| Crate | Qué es | Para qué en Taquilla | En Java | Capítulo |
|-------|--------|----------------------|---------|----------|
| `tokio` | Runtime asíncrono: planificador de tareas, red, temporizadores, canales | La base de todos los servicios | Hilos virtuales + `java.util.concurrent` + Netty | [09](09-async-tokio.md) |
| `tokio-util` | Utilidades para Tokio | `CancellationToken` para el apagado ordenado | — | [09](09-async-tokio.md) |
| `tokio-stream` | Adaptadores entre canales de Tokio y `Stream` | El *stream* de disponibilidad de gRPC | Reactor `Flux` | [13](13-grpc-tonic.md) |
| `futures-util` | Combinadores para futures y *streams* (`next`, `map`...) | Recorrer mensajes de NATS y *streams* gRPC | Operadores de `CompletableFuture` y `Flux` | [13](13-grpc-tonic.md), [14](14-eventos-bus-outbox.md) |

## Web y REST

| Crate | Qué es | Para qué en Taquilla | En Java | Capítulo |
|-------|--------|----------------------|---------|----------|
| `axum` | Biblioteca web: rutas, extractores, respuestas | `catalog`, `gateway`, `tickets` y los puertos de administración | Spring MVC | [10](10-api-rest-axum.md) |
| `hyper` | Implementación de HTTP/1.1 y HTTP/2 | Va debajo de Axum y Tonic; no se usa directamente | Tomcat, Netty | [10](10-api-rest-axum.md) |
| `tower` | El trait `Service` y la composición de *middleware* | Capas compartidas por REST y gRPC; `oneshot` en los tests | La cadena de filtros de Servlet | [10](10-api-rest-axum.md) |
| `tower-http` | *Middleware* HTTP ya hecho | Trazas por petición, *timeout*, `x-correlation-id` | Filtros de Spring | [10](10-api-rest-axum.md) |

## Datos

| Nombre | Qué es | Para qué en Taquilla | En Java | Capítulo |
|--------|--------|----------------------|---------|----------|
| PostgreSQL | Base de datos relacional | Datos de todos los servicios, *outbox* e idempotencia | Lo mismo | [11](11-persistencia-sqlx.md) |
| `sqlx` | Cliente SQL asíncrono con consultas comprobadas al compilar, *pool* y migraciones | Repositorios, transacciones, tests contra una base real | JDBC + HikariCP + Flyway | [11](11-persistencia-sqlx.md) |
| `sqlx-cli` | Línea de comandos de SQLx | `sqlx migrate run`, `cargo sqlx prepare` | Plugin de Flyway | [11](11-persistencia-sqlx.md) |

## gRPC

| Nombre | Qué es | Para qué en Taquilla | En Java | Capítulo |
|--------|--------|----------------------|---------|----------|
| gRPC | Protocolo de llamadas remotas sobre HTTP/2 con contrato | Comunicación `gateway` → `booking` | Lo mismo | [13](13-grpc-tonic.md) |
| Protocol Buffers | Lenguaje de contratos (`.proto`) y formato binario | El contrato `booking.proto` | Lo mismo | [13](13-grpc-tonic.md) |
| `protoc` | Compilador de `.proto` (programa externo) | Lo invoca `build.rs` | Lo mismo | [13](13-grpc-tonic.md) |
| `prost` | Mensajes protobuf como `struct` de Rust | Los tipos generados | `protobuf-java` | [13](13-grpc-tonic.md) |
| `tonic` | gRPC para Rust: servidor y cliente | El servicio `booking` y el cliente del `gateway` | `grpc-java` | [13](13-grpc-tonic.md) |
| `tonic-prost-build` | Generador de código para `build.rs` | Crea cliente, mensajes y trait del servidor | El plugin de Maven de protobuf | [13](13-grpc-tonic.md) |
| `tonic-health`, `tonic-reflection` | Servicios estándar de salud y de descubrimiento del esquema | Sondas y `grpcurl` sin el `.proto` | `grpc-services` | [13](13-grpc-tonic.md) |

## Mensajería

| Nombre | Qué es | Para qué en Taquilla | En Java | Capítulo |
|--------|--------|----------------------|---------|----------|
| NATS | Servidor de mensajería ligero | El bus por el que viajan los eventos | Kafka, RabbitMQ | [14](14-eventos-bus-outbox.md) |
| JetStream | La capa de persistencia de NATS: *streams* y consumidores duraderos | Que ningún evento se pierda si un servicio está caído | Los *topics* y *consumer groups* de Kafka | [14](14-eventos-bus-outbox.md) |
| `async-nats` | Cliente oficial de NATS para Rust | Publicar desde el *relay* y consumir | `jnats`, Spring Kafka | [14](14-eventos-bus-outbox.md) |

Además, tres **patrones** que no son bibliotecas sino formas de diseñar, y que se confunden con ellas:

| Patrón | Qué resuelve | Capítulo |
|--------|--------------|----------|
| *Transactional outbox* | Guardar un cambio y publicar su evento sin que pueda ocurrir lo uno sin lo otro | [14](14-eventos-bus-outbox.md) |
| Consumidor idempotente | Que un evento entregado dos veces se aplique una | [14](14-eventos-bus-outbox.md) |
| Saga | Coordinar un proceso entre varios servicios sin una transacción común, con compensaciones | [15](15-saga-servicios.md) |

## Seguridad de las entradas

| Crate | Qué es | Para qué en Taquilla | En Java | Capítulo |
|-------|--------|----------------------|---------|----------|
| `hmac`, `sha2` | Firma HMAC con SHA-256 | Firmar el código de cada entrada | `javax.crypto.Mac` | [15](15-saga-servicios.md) |
| `hex` | Convertir bytes a texto hexadecimal y al revés | Leer las claves y escribir la firma | `HexFormat` | [15](15-saga-servicios.md) |
| `qrcode` | Dibujar códigos QR | El QR de la entrada, en SVG | ZXing | [15](15-saga-servicios.md) |

## Observabilidad y operación

| Nombre | Qué es | Para qué en Taquilla | En Java | Capítulo |
|--------|--------|----------------------|---------|----------|
| `tracing` | Logs estructurados y *spans* | Todos los logs, con el `correlation_id` | SLF4J + MDC | [16](16-observabilidad-produccion.md) |
| `tracing-subscriber` | Filtra, formatea y exporta lo que emite `tracing` | Salida en texto o JSON, nivel con `RUST_LOG` | Logback | [16](16-observabilidad-produccion.md) |
| OpenTelemetry (`opentelemetry`, `opentelemetry-otlp`, `tracing-opentelemetry`) | Estándar de telemetría y su protocolo OTLP | Enviar las trazas a Jaeger | OpenTelemetry Java Agent | [16](16-observabilidad-produccion.md) |
| Jaeger | Servidor y web para explorar trazas | Seguir una compra por los servicios | Lo mismo, o Zipkin | [16](16-observabilidad-produccion.md) |
| `metrics`, `metrics-exporter-prometheus` | Contadores, *gauges* e histogramas, y su exposición en `/metrics` | Métricas de HTTP, reservas, eventos y *outbox* | Micrometer | [16](16-observabilidad-produccion.md) |
| Prometheus | Base de datos de series temporales que recoge métricas | Guardar y consultar las métricas con PromQL | Lo mismo | [16](16-observabilidad-produccion.md) |
| `envy` | Lee variables de entorno a un `struct` con serde | La configuración de cada servicio | `@ConfigurationProperties` | [16](16-observabilidad-produccion.md) |
| Docker y Docker Compose | Contenedores y su arranque conjunto | Levantar PostgreSQL, NATS y los seis servicios | Lo mismo | [11](11-persistencia-sqlx.md), [16](16-observabilidad-produccion.md) |
| `cargo-chef` | Reutiliza en Docker la compilación de dependencias | Imágenes que se reconstruyen en segundos | Capas de Jib | [16](16-observabilidad-produccion.md) |
| *distroless* | Imágenes base mínimas, sin shell | La imagen final de cada servicio | `distroless/java` | [16](16-observabilidad-produccion.md) |
| `cargo deny` | Audita vulnerabilidades, licencias y duplicados de las dependencias | Un trabajo bloqueante del CI | OWASP dependency-check | [16](16-observabilidad-produccion.md) |
| GitHub Actions | Servicio de integración continua | Ejecuta formato, *lints*, tests y la publicación de esta web | Jenkins, GitLab CI | [07](07-modulos-tests.md) |

## Rendimiento

| Nombre | Qué es | Para qué en Taquilla | En Java | Capítulo |
|--------|--------|----------------------|---------|----------|
| `criterion` | *Micro-benchmarks* con estadística | Medir el parser, la búsqueda y los precios | JMH | [17](17-rendimiento-cierre.md) |
| `pprof` | Perfilador por muestreo dentro del proceso | Obtener las pilas del catálogo bajo carga | async-profiler | [17](17-rendimiento-cierre.md) |
| `inferno` | Dibuja *flamegraphs* a partir de pilas | El gráfico del anexo de rendimiento | El visor de async-profiler | [17](17-rendimiento-cierre.md) |
| `oha` | Generador de carga HTTP | Peticiones por segundo y percentiles | `wrk`, Gatling | [17](17-rendimiento-cierre.md) |

## Dónde se explica cada concepto de Rust

| Concepto | Capítulo |
|----------|----------|
| Variables, tipos, funciones, `struct`, `enum`, `Option`, `Result`, traits (primer contacto) | [00](00-fundamentos.md) |
| Cargo, crates, workspace, ediciones, perfiles, `unsafe` | [01](01-entorno-cargo.md) |
| *Ownership*, movimiento, `Copy`, `Clone`, préstamos `&` y `&mut`, *slices*, `Drop` | [02](02-ownership-borrowing.md) |
| `derive`, enums con datos, `match`, `if let`, `let ... else`, *typestate* | [03](03-structs-enums-dominio.md) |
| `Result`, `?`, `From`, `thiserror`, `anyhow`, `panic!` | [04](04-errores.md) |
| Traits, genéricos, `impl Trait`, `dyn Trait`, `Box`, newtypes, regla de coherencia, `macro_rules!` | [05](05-traits-genericos.md) |
| `Vec`, `HashMap`, iteradores, *closures* (`Fn`, `FnMut`, `FnOnce`), `move`, serde | [06](06-colecciones-serde.md) |
| Módulos, `pub`, `use`, documentación, tests, *lints*, CI | [07](07-modulos-tests.md) |
| *Lifetimes*, `'static`, `Cow`, `Rc`, `Arc`, `RefCell`, `Mutex`, `RwLock`, hilos | [08](08-lifetimes-estado-compartido.md) |
| `async`/`.await`, futures, tareas, canales, `select!`, cancelación | [09](09-async-tokio.md) |
| Extractores, `IntoResponse`, capas, *features* de Cargo | [10](10-api-rest-axum.md) |
| Macros que comprueban SQL, transacciones como valores, `async fn` en traits | [11](11-persistencia-sqlx.md) |
| `Send`, `Sync`, atómicos, `Ordering` | [12](12-concurrencia-reservas.md) |
| `build.rs`, `Stream`, `Pin`, regla del huérfano | [13](13-grpc-tonic.md) |
| Enums serializados, futuros `Send`, errores en caja | [14](14-eventos-bus-outbox.md) |
| Exhaustividad de `match`, `Debug` a mano, compatibilidad con `dyn` | [15](15-saga-servicios.md) |
| *Spans*, `Option<Layer>`, `for<'de>` | [16](16-observabilidad-produccion.md) |
| `black_box`, perfiles de compilación, SIMD | [17](17-rendimiento-cierre.md) |
