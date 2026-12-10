# Design

## Context

`booking` (módulos 12 y 13) y `catalog` (módulo 11) cambian estado en PostgreSQL. No existe transacción que abarque a la vez PostgreSQL y el bus.

## Goals / Non-Goals

**Goals:**
- Ningún cambio confirmado queda sin anunciar, y ningún evento anuncia un cambio que no se confirmó.
- Publicación en el orden en que se escribieron los eventos.
- Un mensaje venenoso no bloquea al resto.
- El efecto de un evento se aplica una vez por consumidor aunque llegue varias veces.

**Non-Goals:**
- Entrega exactamente una vez de punta a punta (imposible sin transacción distribuida).
- Consumidores de negocio (módulo 15).
- Limpieza periódica de `outbox` y `processed_events` publicados (operación, fuera del curso).

## Decisions

- **Outbox transaccional** en lugar de publicar tras el `commit` o usar CDC (Debezium): sin infraestructura extra y con el patrón visible en el código.
- **`seq` identidad** para ordenar: `created_at` es la hora de inicio de la transacción y empata dentro de ella.
- **El relay se para en el primer fallo** y marca solo lo publicado: preserva el orden.
- **`for update skip locked`**: varias réplicas del relay se reparten el trabajo.
- **`Nats-Msg-Id` = id del evento** con ventana de 2 minutos: reduce duplicados del relay; la idempotencia del consumidor cubre el resto.
- **Trait `Publisher`** con `impl Future + Send`: el relay se prueba con un bus falso y no depende de NATS.
- **Idempotencia por id** (`processed_events` con clave `(consumer, event_id)`) en la misma transacción que el efecto, no por estado.
- **`RetryPolicy::verdict` pura**: espera exponencial de 500 ms a 30 s, cartas muertas al quinto intento; los mensajes ilegibles van a la DLQ sin reintentar.
- **DLQ en `taquilla.dlq.<consumidor>`**, dentro del mismo stream, con cabeceras de motivo y tema original; después, `term`.
- **NATS JetStream** frente a Kafka: un binario, cliente Rust puro; los patrones valen para ambos.

## Risks / Trade-offs

- Los reintentos con `nak` alteran el orden de consumo: los consumidores no deben depender de él.
- `outbox` y `processed_events` crecen sin límite hasta que exista una purga.
- El test de NATS vacía el stream compartido: solo puede haber uno en ejecución.
