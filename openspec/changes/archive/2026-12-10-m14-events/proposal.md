# Proposal

## Why

El flujo de venta atraviesa `booking`, `payments`, `tickets` y `notifications`. Si cada paso llamara al siguiente por red, un fallo intermedio dejaría reservas a medias. Con eventos, cada servicio anota en su propia base qué ha ocurrido y los demás reaccionan. Este módulo construye esa tubería con garantías razonables; el 15 la usa para la saga.

## What Changes

- Crate `taquilla-events`: `Envelope<T>` y `DomainEvent` (*adjacent tagging*, temas `taquilla.<servicio>.<evento>`), `outbox::enqueue`, `publish_pending` y `relay` con apagado ordenado, `bus` sobre NATS JetStream (stream `TAQUILLA`, deduplicación por `Nats-Msg-Id`, consumidores duraderos) y `consumer` (idempotencia con `processed_events`, reintentos con espera exponencial y cola de cartas muertas).
- Migración `0004_events.sql`: columna `outbox.seq` para el orden y tabla `processed_events`.
- `booking` escribe `SeatsReserved`, `BookingCancelled` y `BookingExpired` en la misma transacción que el cambio; `BookingRequest` lleva `correlation_id`. `catalog` escribe `ShowPublished`.
- Los dos servicios arrancan el *relay* si existe `NATS_URL`.
- `docker-compose.yml` con NATS (JetStream y monitorización); el CI arranca NATS y ejecuta los tests de eventos.
- Capítulo 14 del curso y notas de evolución en los capítulos 12 y 13.

## Capabilities

### New Capabilities
- `domain-events`: catálogo de eventos, sobre y reglas de evolución.
- `event-delivery`: outbox, relay, bus y consumidores idempotentes.

### Modified Capabilities
- Ninguna (los cambios de `booking` y `catalog` se describen en `event-delivery`).

## Impact

- Dependencias del *workspace*: `async-nats`, `futures-util` y `bytes`.
- Infraestructura: NATS 2 con JetStream.
