# Retrospectiva

Cierre del curso (módulo 17). La primera parte la escribe quien construyó Taquilla mientras redactaba el curso; la segunda es para ti, cuando lo termines.

## Lo que costó más

- **Lifetimes en la frontera del `async`.** El *borrow checker* en código síncrono se aprende pronto. Lo difícil llega cuando un futuro debe ser `Send + 'static` para `tokio::spawn`: un `&str` prestado que en Java ni se nota obliga a decidir si clonar, usar `Arc` o reorganizar la tarea. El capítulo 14 lo acabó resolviendo con un `Handler` que devuelve `impl Future + Send`, y el 15 con `String` clonados donde un `Box::leak` parecía más cómodo.
- **SQLx en tiempo de compilación.** Que `query!` compruebe el SQL contra la base es una red de seguridad enorme, pero hay que mantener `.sqlx/` al día (`cargo sqlx prepare`) y aplicar las migraciones solo con `sqlx migrate`, nunca a mano, o el registro de migraciones se desincroniza (pasó en el módulo 15).
- **Clippy pedante.** Con `-D warnings`, cada versión nueva del compilador trae lints nuevos (`assert_is_empty`, `unused_async_trait_impl`). Merece la pena, pero hay que contar con ello al actualizar el *toolchain*.
- **El ecosistema se mueve.** `async-nats` deprecó un alias entre versiones menores, OpenTelemetry cambia de API cada pocos meses y `cargo deny` encontró en el módulo 16 dos avisos reales y en el 17 un tercero (una dependencia de `pprof`). En Java, Spring Boot amortigua mucho de esto.

## Lo que se echa de menos de Java

- **Introspección en tiempo de ejecución.** No hay un JFR integrado ni un `jcmd` para pedir un volcado al proceso vivo; perfilar exige preparar el binario (el perfil `profiling`, `pprof`).
- **Un framework que decide.** Spring trae configuración, salud, métricas y trazas con una dependencia. En Rust, `taquilla-service` hace lo mismo en unas 600 líneas propias (con sus tests): más control y menos magia, pero hay que escribirlas.
- **Depurar `async`.** Las pilas de llamadas de futuros anidados (mira el *flamegraph*) son largas y poco legibles.

## Qué haría distinto

- **Separar antes la lectura del catálogo.** El listado decodifica el JSON de cada sesión para contar sesiones y tomar la primera fecha. Una consulta de resumen (`count(*)`, `min(starts_at)` por espectáculo) lo evita. Se hizo en una revisión posterior y dio bastante más de lo estimado: un 80 % más de peticiones por segundo, porque además de la CPU ahorra una consulta por petición.
- **Fechas con `jiff` desde el principio.** `chrono` está sin mantenimiento (RUSTSEC-2026-0543) y cambiarlo ahora toca el dominio, las consultas y los DTO.
- **Propagar `traceparent`.** El `correlation_id` basta para buscar en logs y en Jaeger, pero el contexto estándar de OpenTelemetry uniría las trazas de los servicios en un solo árbol.
- **Pruebas de carga en el CI.** El escenario «aceptadas = aforo» corre a mano; un job nocturno lo convertiría en una garantía.

## Decisiones de diseño que sorprendieron

- **El *typestate* y los `enum` exhaustivos** atraparon en compilación errores que en Java habrían sido un `IllegalStateException` en producción: añadir un evento al `enum DomainEvent` obligó a decidir qué hace cada consumidor con él.
- **El cuello de botella nunca fue Rust.** En todas las medidas del módulo 17, PostgreSQL usó más CPU que el servicio. La mejora más grande vino de quitar un `ping` que SQLx hace por defecto, no de optimizar código propio.
- **`Option<Layer>` como capa** y **`impl Trait` en argumentos**: piezas pequeñas del sistema de tipos que eliminan clases enteras de *boilerplate* (`Box<dyn ...>`, interfaces de una sola implementación).
- **El *outbox* resolvió más de lo previsto:** además de la atomicidad entre la base y el bus, dio un *gauge* (`taquilla_outbox_pending`) que dice si el sistema está sano.

## Definición de «terminado»

La del [caso práctico](plan/00-caso-practico.md#definición-de-terminado), revisada:

- [x] Los seis servicios arrancan con `docker compose up` ([capítulo 16](curso/16-observabilidad-produccion.md#todo-con-un-comando)).
- [x] 1.000 compradores concurrentes sobre 100 plazas dan exactamente 100 entradas: en el almacén (`stampede`, [capítulo 12](curso/12-concurrencia-reservas.md)) y de punta a punta por el *gateway* ([informe](informe-rendimiento.md#4-prueba-de-carga-del-flujo-de-reserva)).
- [x] Un pago rechazado libera el aforo, y una reserva caducada también ([capítulo 15](curso/15-saga-servicios.md), tests de la saga).
- [x] Reenviar el mismo evento dos veces no produce efectos duplicados (`processed_events` y las claves de negocio, capítulos 14 y 15).
- [x] Una petición se sigue de extremo a extremo por su `correlation_id` (prueba manual del capítulo 16).
- [x] `cargo fmt --check`, `cargo clippy -- -D warnings` y `cargo test` pasan en CI, además de `cargo deny` y los tests contra PostgreSQL y NATS.
- [x] Informe de rendimiento con comparación frente a una versión equivalente en Java ([informe](informe-rendimiento.md)).

## Tu retrospectiva

Cuando termines el curso, responde aquí (o en una copia):

1. ¿Qué concepto te costó más, y qué te hizo entenderlo?
2. ¿Qué echas de menos de Java? ¿Y qué no echarías de menos nunca más?
3. ¿Qué harías distinto si empezaras Taquilla hoy?
4. ¿Qué decisión de diseño te sorprendió?
5. ¿En qué tipo de servicio elegirías Rust, y en cuál seguirías con Java?
