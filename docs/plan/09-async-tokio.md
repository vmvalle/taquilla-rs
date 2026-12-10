# 09 · Async y Tokio

**Fase B · Async y web** · Tiempo estimado: 10-12 h · Dificultad para un dev Java: ★★★

## Objetivo

Comprender el modelo `async/await` de Rust, usar el runtime Tokio (tareas, temporizadores, canales, `select!`) y evitar los errores clásicos: bloquear el runtime y mantener cerrojos a través de un `.await`.

## Conexión con Taquilla

Tres piezas de Taquilla son asíncronas por naturaleza:

1. **Cobro simulado** en `payments`: una llamada lenta que puede fallar o agotar el tiempo.
2. **Expiración de reservas** en `booking`: un trabajo periódico en segundo plano.
3. **Apagado ordenado**: los servicios deben terminar lo que están haciendo antes de salir.

Las construirás aquí con datos en memoria. Más adelante se conectarán a Postgres y al bus.

## Lectura mínima

1. Libro, capítulo sobre async/await (en la edición 2024, el capítulo 17).
2. [Tutorial de Tokio](https://tokio.rs/tokio/tutorial): *Hello Tokio*, *Spawning*, *Shared state*, *Channels*, *I/O*, *Async in depth* y *Select*. Opcional: *Graceful shutdown*.
3. Ejemplos de [mini-redis](https://github.com/tokio-rs/mini-redis): lee `server.rs` para ver apagado ordenado y límite de conexiones con un semáforo.
4. Opcional: el [Async Book](https://rust-lang.github.io/async-book/) para entender los futures por dentro.

## Puente desde Java

| Java | Rust / Tokio |
|------|--------------|
| `CompletableFuture` / reactor | `Future`: se compone con `async` y `.await` |
| Hilos virtuales (Loom) | Tareas ligeras de Tokio (`tokio::spawn`) sobre pocos hilos |
| El futuro empieza a ejecutarse al crearlo | Un future de Rust **no hace nada hasta que se le hace `.await` o se lanza** |
| `ExecutorService` | Runtime de Tokio (`#[tokio::main]`) |
| `BlockingQueue` | `tokio::sync::mpsc` |
| `Semaphore` | `tokio::sync::Semaphore` |
| `ScheduledExecutorService` | `tokio::time::interval` |
| Cancelar con `Future.cancel` | Soltar (`drop`) el future lo cancela en el siguiente punto `.await` |
| Pool de hilos bloqueantes | `tokio::task::spawn_blocking` |

Pregunta guía: **¿qué ocurre si este future se cancela justo antes de cada `.await`?** Es la *seguridad ante cancelación*.

## Concepto → Taquilla

**Simulador de cobro determinista** (sin aleatoriedad, para poder testear):

```rust
use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum PagoError {
    #[error("pago rechazado por la pasarela")]
    Rechazado,
    #[error("la pasarela no respondió a tiempo")]
    Timeout,
}

pub async fn cobrar(id: ReservaId, importe: Dinero) -> Result<Pago, PagoError> {
    // La latencia depende del identificador: reproducible en tests.
    let n = id.0.as_u128();
    tokio::time::sleep(Duration::from_millis(50 + (n % 350) as u64)).await;
    if n % 10 == 0 {
        Err(PagoError::Rechazado)
    } else {
        Ok(Pago { reserva: id, importe })
    }
}

pub async fn cobrar_con_limite(id: ReservaId, importe: Dinero) -> Result<Pago, PagoError> {
    tokio::time::timeout(Duration::from_secs(2), cobrar(id, importe))
        .await
        .map_err(|_| PagoError::Timeout)?
}
```

**Cola de cobros con límite de concurrencia:**

```rust
use std::sync::Arc;
use tokio::sync::{mpsc, Semaphore};

pub async fn procesar_cobros(mut rx: mpsc::Receiver<(ReservaId, Dinero)>) {
    let limite = Arc::new(Semaphore::new(50));
    while let Some((id, importe)) = rx.recv().await {
        let permiso = Arc::clone(&limite).acquire_owned().await.expect("semáforo cerrado");
        tokio::spawn(async move {
            match cobrar_con_limite(id, importe).await {
                Ok(pago) => tracing::info!(?pago, "pago confirmado"),
                Err(e) => tracing::warn!(error = %e, "pago fallido"),
            }
            drop(permiso); // libera la plaza
        });
    }
}
```

**Trabajo periódico con apagado ordenado**, usando `CancellationToken` de `tokio-util`:

```rust
use tokio_util::sync::CancellationToken;

pub async fn bucle_expiracion(token: CancellationToken) {
    let mut tic = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = tic.tick() => expirar_vencidas().await,
            _ = token.cancelled() => {
                tracing::info!("expiración detenida");
                break;
            }
        }
    }
}

#[tokio::main]
async fn main() {
    let token = CancellationToken::new();
    let tarea = tokio::spawn(bucle_expiracion(token.clone()));

    tokio::signal::ctrl_c().await.expect("no se pudo escuchar Ctrl+C");
    token.cancel();
    tarea.await.expect("la tarea de expiración falló");
}
```

## Entregable

1. Crea un binario de práctica `services/payments` con `cobrar`, `cobrar_con_limite` y `procesar_cobros`.
2. Test con `#[tokio::test(start_paused = true)]` y `tokio::time::advance`: demuestra el *timeout* sin esperar tiempo real (requiere la característica `test-util` de Tokio).
3. Lanza 1.000 cobros por el canal con límite 50 y comprueba con un contador atómico que **nunca** hay más de 50 en vuelo.
4. Implementa `bucle_expiracion` sobre un `Arc<tokio::sync::Mutex<Vec<ReservaPendiente>>>` en memoria que retire las vencidas según un reloj inyectado.
5. Apagado ordenado: al pulsar Ctrl+C se terminan los cobros en curso (usa `JoinSet` o un contador) antes de salir.
6. Escribe en `docs/async.md` un ejemplo **incorrecto** que bloquee el runtime con `std::thread::sleep` dentro de una tarea, mide el efecto y arréglalo con `tokio::time::sleep`.
7. `git tag m09`.

## Autoevaluación

- [ ] Sabes explicar qué es un future y por qué no avanza sin que alguien lo sondee.
- [ ] Sabes por qué `std::thread::sleep` o una llamada bloqueante dentro de una tarea es un error grave.
- [ ] Sabes cuándo usar `tokio::sync::Mutex` y cuándo `std::sync::Mutex` (y por qué un guardia `std` no debe cruzar un `.await`).
- [ ] Puedes razonar sobre qué se pierde si una rama de `select!` se cancela a medias.
- [ ] Sabes qué hace `spawn_blocking` y cuándo lo necesitas.

## Trampas habituales

- Canales sin límite (`unbounded`): se llenan en silencio. Usa canales acotados y decide qué hacer cuando están llenos.
- Lanzar tareas con `spawn` y descartar su `JoinHandle`: los errores y pánicos se pierden.
- Anotar `async fn` en un trait y querer usarlo como `dyn Trait`: las `async fn` en traits no son *dyn-compatibles*. Usa genéricos o el crate `async-trait`. Lo retomarás en el módulo 11.
- Creer que más tareas siempre es más rápido: el cuello suele estar fuera (base de datos, red).

---

Anterior: [08 · Lifetimes y smart pointers](08-lifetimes-smart-pointers.md) · [Índice](README.md) · Siguiente: [10 · API REST con Axum](10-api-rest-axum.md)
