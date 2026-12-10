# Aprende Rust construyendo Taquilla

Plan de estudio para desarrolladores Java backend. Cada módulo es un fichero Markdown que enseña un bloque de Rust y lo aplica de inmediato a **Taquilla**, una plataforma de venta de entradas para conciertos, eventos deportivos y cine, con API REST, servicios gRPC y una arquitectura dirigida por eventos.

La idea central: **no se estudia un concepto en abstracto, se estudia cuando Taquilla lo necesita.** Así cada tema tiene un motivo, un entregable y una forma de comprobar que lo dominas.

- Descripción completa del proyecto: [00-caso-practico.md](00-caso-practico.md)
- Libros, cursos y documentación de referencia: [00-recursos.md](00-recursos.md)

## Cómo usar cada módulo

1. Lee *Conexión con Taquilla* (5 min): por qué lo necesitas ahora.
2. Haz la *Lectura mínima* en el orden indicado. Los enlaces están en [00-recursos.md](00-recursos.md).
3. Revisa el *Puente desde Java* para anclar el concepto a lo que ya sabes.
4. Implementa el *Entregable* en tu repositorio de Taquilla.
5. Pasa la *Autoevaluación*. Si fallas más de dos puntos, repasa antes de avanzar.
6. Cierra con `git tag mNN` (por ejemplo `m03`) para poder volver atrás.

Regla de oro: **lee lo mínimo, escribe código pronto.** El compilador de Rust es el mejor profesor; sus mensajes de error son parte del temario.

## Mapa de módulos

| # | Módulo | Concepto de Rust | Pieza de Taquilla | Semana |
|---|--------|------------------|-------------------|--------|
| 00 | [Fundamentos del lenguaje](../curso/00-fundamentos.md) (añadido tras la 1.0) | variables, tipos, funciones, control de flujo, `struct` + `impl`, enums, traits | crate de práctica `taquilla-basics` | 0 |
| 01 | [Entorno, Cargo y workspace](01-entorno-cargo.md) | toolchain, cargo, workspaces | esqueleto del repositorio | 1 |
| 02 | [Ownership y borrowing](02-ownership-borrowing.md) | move, préstamos, slices | totales de reserva sin clonar, transición por movimiento | 1 |
| 03 | [Structs, enums y pattern matching](03-structs-enums-dominio.md) | tipos algebraicos, `match`, `Option` | modelo de dominio y máquina de estados de la reserva | 2 |
| 04 | [Gestión de errores](04-errores.md) | `Result`, `?`, `thiserror`, `anyhow` | `ReservaError` y validaciones | 2 |
| 05 | [Traits y genéricos](05-traits-genericos.md) | traits, genéricos, `dyn`, `From`, newtype | `Dinero`, políticas de precio, repositorios | 3 |
| 06 | [Colecciones, iteradores y serde](06-colecciones-iteradores.md) | `Vec`, `HashMap`, iteradores, closures, serde | catálogo en memoria, búsqueda y JSON | 3 |
| 07 | [Módulos, tests y calidad](07-modulos-tests.md) | módulos, visibilidad, tests, clippy | crate `domain` ordenado y CI | 4 |
| 08 | [Lifetimes y smart pointers](08-lifetimes-smart-pointers.md) | lifetimes, `Box`, `Rc`, `Arc`, `Mutex` | parser de consultas, catálogo compartido | 4 |
| 09 | [Async y Tokio](09-async-tokio.md) | futures, tareas, canales, `select!` | simulador de pagos, expiración de reservas | 5 |
| 10 | [API REST con Axum](10-api-rest-axum.md) | extractores, estado, capas tower | servicio `catalog` | 6 |
| 11 | [Persistencia con SQLx](11-persistencia-sqlx.md) | queries verificadas, transacciones | Postgres para `catalog` y `booking` | 7 |
| 12 | [Concurrencia y consistencia](12-concurrencia-reservas.md) | `Send`/`Sync`, locks, atomics | reservas sin sobreventa | 8 |
| 13 | [gRPC con Tonic](13-grpc-tonic.md) | protobuf, servicios, streaming | `booking` por gRPC y `gateway` REST | 9-10 |
| 14 | [Eventos y bus de mensajes](14-eventos-bus-outbox.md) | serde de enums, JetStream, outbox | crate `events`, relay, consumidores idempotentes | 11-12 |
| 15 | [Saga y servicios consumidores](15-saga-servicios.md) | coreografía, compensación, HMAC | `payments`, `tickets`, `notifications` | 13-14 |
| 16 | [Observabilidad y producción](16-observabilidad-produccion.md) | tracing, métricas, Docker, CI | stack completo con docker compose | 15 |
| 17 | [Rendimiento y cierre](17-rendimiento-cierre.md) | benchmarks, perfilado | informe final y comparación con Java | 16 |

## Fases

| Fase | Módulos | Resultado |
|------|---------|-----------|
| A. Lenguaje | 01-08 | Dominio de Taquilla modelado, probado y sin I/O |
| B. Async y web | 09-10 | Servicio `catalog` en marcha con datos en memoria |
| C. Datos y consistencia | 11-12 | Persistencia real y reservas sin sobreventa |
| D. Sistema distribuido | 13-15 | gRPC, bus de eventos y saga completa |
| E. Producción | 16-17 | Observabilidad, contenedores, rendimiento medido |

El ritmo previsto es de unas **16 semanas a 6-8 horas por semana**. Si ya dominas algún bloque, comprime: los módulos 01 y 07 se pueden hacer en una tarde.

## Requisitos

- Experiencia sólida en Java backend (Spring, SQL, REST). No se explican conceptos generales de backend.
- Docker y docker compose (Postgres y NATS en local).
- `rustup` con el toolchain estable reciente. El plan asume la **edición 2024**.
- Editor: VS Code con rust-analyzer, o RustRover.
- Desde el módulo 11: `sqlx-cli`. Desde el 13: `protoc`. Desde el 17: `k6` u `oha`.

## Convenciones

- El nombre comercial del producto (concierto, partido, película) es **espectáculo**. Un **evento de dominio** es un mensaje del bus. Se evita la palabra «evento» a secas para no mezclarlos.
- Los identificadores del dominio van en español, igual que los mensajes de error.
- Las versiones de crates cambian deprisa. Los fragmentos de código ilustran la idea; contrasta firmas y versiones en docs.rs antes de copiar. Referencias verificadas en diciembre de 2026.
- Cada módulo enlaza al anterior y al siguiente al final. Si te pierdes, vuelve a este índice.
