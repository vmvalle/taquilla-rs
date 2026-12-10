# Design

## Context

El dominio es síncrono y sin I/O. Ningún servicio hace todavía trabajo concurrente.

## Goals / Non-Goals

**Goals:**
- Nunca más de N cobros simultáneos contra la pasarela.
- Ningún cobro en vuelo perdido al apagar.
- Tests deterministas y rápidos para plazos y temporizadores.

**Non-Goals:**
- Pasarela real, reintentos o idempotencia (módulos 12 y 15).
- Persistencia de reservas pendientes (módulo 11).

## Decisions

- **Pasarela simulada determinista** (latencia y rechazo según el id) en lugar de aleatoria: tests reproducibles sin semillas.
- **`impl Future + Send` en el trait** en lugar de `async fn`: garantiza `Send` para `tokio::spawn`; sin `async-trait` porque no hace falta `dyn`.
- **Semáforo + `JoinSet`** en lugar de `buffer_unordered`: hace visible cada pieza para el curso y permite esperar las tareas en vuelo al apagar.
- **Permiso antes de leer el canal**: la cola no saca peticiones que no puede atender; las que quedan en el canal se cuentan como no iniciadas.
- **`std::sync::Mutex` para las reservas pendientes** (el plan proponía el de Tokio): el cerrojo nunca cruza un `.await`.
- **Dos relojes**: el de Tokio (cuándo se ejecuta el bucle, pausable en tests) y `Clock` (hora de negocio, inyectada).

## Risks / Trade-offs

- [Un *timeout* puede ocultar un cobro hecho] → Se distingue `Timeout` de `Rejected`; la idempotencia llega en el módulo 12.
- [`panic = "abort"` en `release`] → Un `panic` en una tarea termina el proceso; documentado en el capítulo.
