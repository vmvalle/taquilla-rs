# Aprende Rust construyendo Taquilla

Curso práctico de Rust para desarrolladores Java backend. Cada capítulo enseña un bloque del lenguaje o del ecosistema y lo aplica de inmediato a **Taquilla**, una plataforma de venta de entradas para conciertos, partidos y cine con API REST, servicios gRPC y arquitectura dirigida por eventos.

La idea central: **no se estudia un concepto en abstracto, se estudia cuando Taquilla lo necesita.** Todo lo que se explica aquí existe en el repositorio, y cada explicación enlaza a la línea exacta de código que la aplica.

> [!TIP]
> En la web del curso, el botón ⌄ junto a un enlace de código despliega el fragmento sin salir de la página. Los cuestionarios y la autoevaluación guardan tu progreso en el navegador.

## El recorrido

El curso tiene cinco fases. Las dos primeras enseñan el lenguaje y la programación asíncrona; las tres siguientes lo aplican a un sistema distribuido completo. Cada capítulo se apoya en los anteriores, así que conviene seguirlos en orden.

```mermaid
flowchart LR
    A["<b>A · Lenguaje</b><br/>00 a 08<br/>sintaxis, ownership, tipos,<br/>errores, traits, tests"] --> B["<b>B · Async y web</b><br/>09 y 10<br/>Tokio y una API REST<br/>con Axum"]
    B --> C["<b>C · Datos</b><br/>11 y 12<br/>PostgreSQL con SQLx<br/>y reservas sin sobreventa"]
    C --> D["<b>D · Sistema distribuido</b><br/>13 a 15<br/>gRPC, eventos con NATS<br/>y una saga"]
    D --> E["<b>E · Producción</b><br/>16 y 17<br/>observabilidad, Docker<br/>y rendimiento"]
```

**Qué se da por sabido.** Programar en Java (o en otro lenguaje con clases y genéricos), SQL básico, qué es una API REST y manejarse en un terminal. **Qué no:** nada de Rust, ni de Tokio, Axum, gRPC, NATS, Prometheus o Docker. Cada tecnología se presenta la primera vez que aparece: qué es, qué problema resuelve y a qué se parece en el mundo Java. El anexo [Mapa de tecnologías](tecnologias.md) las reúne todas en una página.

## Cómo está organizado

| Pieza | Dónde |
|-------|-------|
| Capítulos del curso (este texto) | [`docs/curso/`](.) |
| Arquitectura del sistema: componentes y cómo se comunican | [`arquitectura.md`](arquitectura.md) |
| Guías de operación: poner el proyecto en marcha, arrancar los servicios, pruebas, carga y monitorización | [`docs/guia/`](../guia/README.md) |
| Mapa de tecnologías: qué es cada biblioteca y herramienta, y su equivalente en Java | [`tecnologias.md`](tecnologias.md) |
| Plan de estudio original, por módulos | [`docs/plan/`](../plan/README.md) |
| Caso práctico: arquitectura, glosario y requisitos | [`docs/plan/00-caso-practico.md`](../plan/00-caso-practico.md) |
| Especificaciones vivas (OpenSpec) | [`openspec/specs/`](../../openspec/specs) |
| Historial de cambios por módulo (OpenSpec) | [`openspec/changes/`](../../openspec/changes) |
| Código | [`crates/`](../../crates), [`services/`](../../services) |
| Herramienta que genera esta web | [`tools/course-site/`](../../tools/course-site) |

Cada módulo es una rama de Git Flow (`feature/mNN-tema`) con su propio cambio de OpenSpec: `proposal.md` (por qué), `design.md` (cómo y qué alternativas se descartaron), `specs/` (qué comportamiento queda garantizado) y `tasks.md` (pasos verificables). Leer el cambio antes del capítulo es una buena forma de ver el «porqué» de cada decisión.

> [!TIP]
> ¿Nunca has escrito Rust? Empieza por el [capítulo 00](00-fundamentos.md): repasa la sintaxis básica (variables, tipos, funciones, `struct` en lugar de clases...) con ejemplos pequeños antes de entrar en el proyecto. Si ya la conoces, salta directamente al 01.

## Cómo estudiar cada capítulo

1. Lee **Qué vas a aprender** y el **Puente desde Java**: anclan el tema a lo que ya sabes.
2. Lee la sección de **conceptos previos** que sigue al puente (la primera tras el puente): presenta las ideas y las tecnologías del capítulo con diagramas y una tabla de vocabulario, antes de entrar en el código.
3. Recorre los conceptos siguiendo los enlaces al código. Despliégalos y léelos con calma.
4. Presta atención a los recuadros **🦀 Sin equivalente en Java**: son las ideas que no puedes traducir de tu experiencia previa.
5. Ejecuta los ejemplos marcados con ▶ y, sobre todo, los que **no compilan a propósito**: los mensajes del compilador son parte del temario.
6. Haz el cuestionario y marca la autoevaluación. Si fallas más de dos puntos, repasa antes de avanzar.
7. Lanza los comandos de la sección **Pruébalo tú** en tu clon del repositorio.

Regla de oro: **lee lo mínimo, escribe código pronto.** El compilador de Rust es el mejor profesor.

## Capítulos

| # | Capítulo | Concepto de Rust | Pieza de Taquilla |
|---|----------|------------------|-------------------|
| 00 | [Fundamentos del lenguaje](00-fundamentos.md) | variables, tipos, funciones, control de flujo, `String`/`&str`, `struct` + `impl`, enums, `Option`, `Result`, traits | crate de práctica `taquilla-basics` |
| 01 | [Entorno, Cargo y workspace](01-entorno-cargo.md) | toolchain, Cargo, workspaces, ediciones | esqueleto del repositorio |
| 02 | [Ownership y borrowing](02-ownership-borrowing.md) | move, préstamos, slices | totales sin copias, pago por movimiento |
| 03 | [Structs, enums y pattern matching](03-structs-enums-dominio.md) | tipos algebraicos, `match`, `Option`, *typestate* | modelo de espectáculos y ciclo de vida de la reserva |
| 04 | [Gestión de errores](04-errores.md) | `Result`, `?`, `thiserror`, `anyhow` | `BookingError` y validaciones |
| 05 | [Traits y genéricos](05-traits-genericos.md) | traits, genéricos, `dyn`, newtypes, `From`, coherencia, `macro_rules!` | `Money`, ids, `PricingPolicy`, `ShowRepository` |
| 06 | [Colecciones, iteradores y serde](06-colecciones-serde.md) | `Vec`, `HashMap`, iteradores, closures, `serde` | `Catalog`, búsqueda, `seed.json` |
| 07 | [Módulos, tests y documentación](07-modulos-tests.md) | módulos, visibilidad, doctests, tests de integración, Clippy, CI | fachada de `taquilla-domain`, `booking_flow` |
| 08 | [Lifetimes y estado compartido](08-lifetimes-estado-compartido.md) | lifetimes, `Cow`, `Rc`/`Arc`, `RefCell`, `Mutex`/`RwLock`, hilos | `Query<'a>`, `SharedCatalog` |
| 09 | [Async con Tokio](09-async-tokio.md) | futures, tareas, canales, semáforos, `select!`, cancelación, tiempo virtual | servicio `payments`: cola de cobros y expiración |
| 10 | [API REST con Axum](10-api-rest-axum.md) | rutas, extractores, `IntoResponse`, capas de Tower, tests con `oneshot`, *features* | servicio `catalog` |
| 11 | [Persistencia con SQLx](11-persistencia-sqlx.md) | Migraciones, `query!`, transacciones, repositorio asíncrono genérico, `#[sqlx::test]` | `PgRepository` del catálogo |
| 12 | [Concurrencia y consistencia](12-concurrencia-reservas.md) | `Send`/`Sync`, atómicos y `Ordering`, estrategias de bloqueo, idempotencia, `SKIP LOCKED` | servicio `booking` |
| 13 | [gRPC con Tonic](13-grpc-tonic.md) | Protocol Buffers, `build.rs`, *streaming*, regla del huérfano, plazos, SSE | `booking` gRPC y `gateway` |
| 14 | [Eventos de dominio y bus de mensajes](14-eventos-bus-outbox.md) | enums con serde, futuros `Send`, idempotencia | outbox, relay a NATS JetStream, consumidores y DLQ |
| 15 | [Saga y servicios consumidores](15-saga-servicios.md) | exhaustividad de `match`, *dyn compatibility*, tiempo constante, `Debug` a mano | `payments`, `tickets` con QR firmado, `notifications`, pruebas de la saga |
| 16 | [Observabilidad y producción](16-observabilidad-produccion.md) | `tracing` y *spans*, `Option<Layer>`, `for<'de>`, métricas, sondas, Docker multietapa, `cargo deny` | `taquilla-service`, imágenes `distroless`, `docker compose` con Prometheus y Jaeger |
| 17 | [Rendimiento y cierre](17-rendimiento-cierre.md) | `criterion` y `black_box`, SIMD con `memchr`, perfiles de compilación, *flamegraphs*, pruebas de carga | benchmarks del dominio, informe frente a Spring Boot, retrospectiva |

Anexos: [Arquitectura del sistema](arquitectura.md) · [Mapa de tecnologías](tecnologias.md) · [Glosario español ↔ código](glosario.md) · [Errores de ownership provocados](errores-ownership.md) · [Errores de lifetimes y estado compartido](errores-lifetimes.md) · [Estrategias de reserva medidas](estrategias-reserva.md) · [La saga de venta paso a paso](saga.md) · [Informe de rendimiento](../informe-rendimiento.md) · [Retrospectiva](../retrospectiva.md).

## Convenciones

- **El código está en inglés** (identificadores, comentarios y mensajes técnicos) y **las explicaciones en español**. El [glosario](glosario.md) relaciona cada término del negocio con su nombre en el código: espectáculo es `Show`, reserva es `Booking`, aforo es `Capacity`...
- El plan original proponía identificadores en español; se cambió para que el código siga las convenciones de la comunidad de Rust y se pueda leer junto a la documentación de los crates.
- Los ejemplos se verifican con el toolchain estable indicado en [`rust-toolchain.toml`](../../rust-toolchain.toml) y la **edición 2024**.
