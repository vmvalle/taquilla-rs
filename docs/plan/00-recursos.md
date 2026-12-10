# Recursos de referencia

Selección de recursos para aprender Rust siendo desarrollador Java backend, ordenados por cuándo usarlos. Verificados en diciembre de 2026. Cada módulo indica qué parte concreta leer; aquí está el catálogo completo.

Volver al [índice](README.md) · Ver el [caso práctico](00-caso-practico.md)

## Núcleo: lo que vas a usar en casi todos los módulos

| Recurso | Para qué | Coste |
|---------|----------|-------|
| [The Rust Programming Language («el Libro»)](https://doc.rust-lang.org/book/) | Referencia principal del lenguaje. La edición online actual asume Rust 1.90 o posterior y `edition = "2024"`. Existe 3.ª edición impresa (No Starch Press, 2026). | Gratis |
| [Rust Book interactivo (Brown University)](https://rust-book.cs.brown.edu) | Mismo libro con quizzes, resaltado y visualizaciones del modelo de ownership. Muy útil para el módulo 02. | Gratis |
| [Rustlings](https://github.com/rust-lang/rustlings) | Ejercicios pequeños que se corrigen con el compilador. Se hacen en paralelo al Libro. | Gratis |
| [Comprehensive Rust (Google)](https://google.github.io/comprehensive-rust/) | Curso del equipo Android de Google para ingenieros con experiencia previa, normalmente de C++ o Java. Pensado para clase; para estudio en solitario úsalo como segunda explicación de un tema. | Gratis |
| [Rust by Example](https://doc.rust-lang.org/rust-by-example/) | Fragmentos ejecutables por tema. Ideal para consultar sintaxis. | Gratis |
| [Documentación de la biblioteca estándar](https://doc.rust-lang.org/std/) | Se abre con `rustup doc --std`. Léela como lees el Javadoc. | Gratis |
| [The Cargo Book](https://doc.rust-lang.org/cargo/) | Workspaces, features, perfiles y publicación. | Gratis |

## Puentes desde Java

- [Rust for Java Developers (guía en mdBook)](https://chrischiedo.github.io/rust-for-java-devs/): tabla de equivalencias Java-Rust por tema (módulos, errores, async, build, logging).
- [Rust for Java developers, codecentric](https://www.codecentric.de/en/knowledge-hub/blog/rust-for-java-developers): introducción paso a paso de 2020. Sirve para ownership, traits y closures; el ecosistema async ha cambiado desde entonces.
- [Rust for Java Developers (Leanpub)](https://leanpub.com/rustforjavadevelopers): libro de pago que explica cada concepto por comparación directa con Java.

## Profundizar en el lenguaje

- [Effective Rust, David Drysdale](https://www.lurklurk.org/effective-rust/): 35 consejos para escribir Rust idiomático. Segundo libro recomendado tras el Libro. Gratis online.
- [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/): lista de comprobación del equipo de bibliotecas de Rust. Gratis.
- [Rust Design Patterns](https://rust-unofficial.github.io/patterns/): patrones, antipatrones e idiomas. Gratis.
- *Rust for Rustaceans*, Jon Gjengset (No Starch Press): nivel intermedio-avanzado. De pago.
- [Crust of Rust, Jon Gjengset (YouTube)](https://www.youtube.com/@jonhoo): sesiones largas de código en directo sobre lifetimes, iteradores, canales, etc. Gratis.
- *Programming Rust*, 3.ª edición (O'Reilly, actualizada a la edición 2024): referencia extensa. De pago.

## Async, concurrencia y backend

- [Tokio tutorial](https://tokio.rs/tokio/tutorial): construye un cliente y servidor Redis paso a paso. Es la mejor introducción práctica a async en Rust.
- [Mini-Redis](https://github.com/tokio-rs/mini-redis): el código final del tutorial, muy comentado. Útil como lectura de código de referencia.
- [Asynchronous Programming in Rust (Async Book)](https://rust-lang.github.io/async-book/): cómo funcionan los futures por dentro.
- [Rust Atomics and Locks, Mara Bos](https://marabos.nl/atomics/): concurrencia de bajo nivel. Gratis online; edición impresa de O'Reilly.
- [Zero To Production In Rust, Luca Palmieri](https://www.zero2prod.com/): construye un servicio de newsletters con tests, base de datos, observabilidad y despliegue. Usa actix-web en lugar de Axum, pero casi todo se traslada. De pago, orientado a desarrolladores backend que ya conocen lo básico.

## Por tecnología de Taquilla

| Tecnología | Documentación | Módulo |
|------------|---------------|--------|
| Axum (0.8, MSRV 1.80) | [docs.rs/axum](https://docs.rs/axum) y [ejemplos](https://github.com/tokio-rs/axum/tree/main/examples) | 10 |
| SQLx (consultas verificadas en compilación) | [docs.rs/sqlx](https://docs.rs/sqlx) | 11, 12 |
| PostgreSQL: bloqueos explícitos | [Explicit Locking](https://www.postgresql.org/docs/current/explicit-locking.html) | 12 |
| Tonic (gRPC; necesita `protoc`) | [github.com/hyperium/tonic](https://github.com/hyperium/tonic) y su tutorial `helloworld-tutorial.md` | 13 |
| NATS JetStream | [docs.rs/async-nats](https://docs.rs/async-nats) y [NATS by Example](https://natsbyexample.com) | 14, 15 |
| Kafka (alternativa) | [rust-rdkafka](https://github.com/fede1024/rust-rdkafka) | 14 |
| Patrón Transactional Outbox | [microservices.io](https://microservices.io/patterns/data/transactional-outbox.html) | 14 |
| Patrón Saga | [microservices.io](https://microservices.io/patterns/data/saga.html) | 15 |
| Consumidor idempotente | [microservices.io](https://microservices.io/patterns/communication-style/idempotent-consumer.html) | 15 |
| tracing y OpenTelemetry | [docs.rs/tracing](https://docs.rs/tracing) y [opentelemetry.io/docs/languages/rust](https://opentelemetry.io/docs/languages/rust/) | 16 |
| cargo-chef (builds Docker con caché) | [github.com/LukeMathWalker/cargo-chef](https://github.com/LukeMathWalker/cargo-chef) | 16 |
| The Rust Performance Book | [nnethercote.github.io/perf-book](https://nnethercote.github.io/perf-book/) | 17 |

## Cómo combinar los recursos sin perderte

1. **Un solo hilo conductor**: el Libro. Los demás recursos son segundas explicaciones cuando algo no encaja.
2. **Rustlings en paralelo**, solo los temas del módulo en curso. Cada módulo indica cuáles.
3. **Effective Rust** en dosis: un par de consejos por módulo, cuando ya hayas escrito código sobre ese tema.
4. **Documentación de crates**: acostúmbrate a abrir docs.rs desde el primer día. Es tu Javadoc.
5. Numeración de capítulos: sigue la **edición 2024 del Libro online**. Si usas otra edición, busca por título del capítulo.

Volver al [índice](README.md)
