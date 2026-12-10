# Tasks

## 1. Eventos

- [x] 1.1 Crate `taquilla-events` con `Envelope` y `DomainEvent`; tests JSON (ida y vuelta, etiquetas, evento antiguo, tipo desconocido, temas)

## 2. Outbox y relay

- [x] 2.1 Migración `0004_events.sql` (`outbox.seq`, `processed_events`)
- [x] 2.2 `enqueue`, `publish_pending` y `relay`; tests con bus falso
- [x] 2.3 `booking` y `catalog` escriben sus eventos; tests de transacción

## 3. Bus y consumidores

- [x] 3.1 Stream `TAQUILLA`, `JetStreamPublisher` con deduplicación y consumidor duradero
- [x] 3.2 `process`, `RetryPolicy` y bucle con DLQ; tests de idempotencia
- [x] 3.3 Test de punta a punta con NATS (deduplicación, DLQ, venenoso sin bloqueo)
- [x] 3.4 Relay en los `main` con `NATS_URL`; prueba manual con el gateway

## 4. Infraestructura y curso

- [x] 4.1 NATS en `docker-compose.yml` y en el CI
- [x] 4.2 Capítulo 14, glosario y notas de evolución
