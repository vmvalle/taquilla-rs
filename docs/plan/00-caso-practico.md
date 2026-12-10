# Caso práctico: Taquilla

Plataforma de venta de entradas para **conciertos, eventos deportivos y cine**. Es lo bastante rica para ejercitar Rust de verdad: dominio con estados, concurrencia real (varios compradores por la misma plaza), APIs REST y gRPC, y comunicación asíncrona por eventos.

Volver al [índice](README.md) · Ver [recursos](00-recursos.md)

## Glosario (importante para no confundirse)

| Término | Significado |
|---------|-------------|
| **Espectáculo** | Lo que se vende: un concierto, un partido o una película. |
| **Sesión** | Una función concreta de un espectáculo, con fecha, recinto y aforo. |
| **Reserva** | Retención temporal de plazas hasta que se paga. Caduca. |
| **Entrada** | Ticket emitido tras el pago, con código QR firmado. |
| **Evento de dominio** | Mensaje publicado en el bus cuando algo ocurre (`AsientosReservados`, `PagoConfirmado`...). |

## Arquitectura

```
Cliente ──REST──► gateway ──REST──► catalog ──► Postgres (catálogo)
                     │
                     └──gRPC──► booking ──► Postgres (reservas + outbox)
                                   │
                                   │ publica eventos de dominio
                                   ▼
                          ┌──────────────────┐
                          │  Bus (NATS JS)   │
                          └──┬─────┬──────┬──┘
                             ▼     ▼      ▼
                        payments tickets notifications
                             │       │
                             └───────┴──► publican PagoConfirmado / EntradaEmitida
```

| Servicio | Protocolo | Responsabilidad | Módulos |
|----------|-----------|-----------------|---------|
| `catalog` | REST | Espectáculos, recintos, sesiones, búsqueda y filtros | 10, 11 |
| `booking` | gRPC | Reservar, confirmar y cancelar sin sobreventa; expirar reservas | 12, 13 |
| `gateway` | REST → gRPC | Única entrada pública; traduce errores y autentica | 13 |
| `payments` | eventos | Cobro simulado, reintentos, rechazo | 15 |
| `tickets` | eventos + REST | Emite entradas con QR firmado y las valida en puerta | 15 |
| `notifications` | eventos | Avisos al comprador (correo simulado) | 15 |

## Modelo de dominio por tipo de espectáculo

| Tipo | Aforo | Precio | Particularidad |
|------|-------|--------|----------------|
| Concierto | Zonas (pista, grada) | Dinámico según ocupación | Picos de demanda al abrir la venta |
| Deportivo | Zonas + abonos | Fijo por zona, descuento por abono | Un abono reserva varias sesiones a la vez |
| Cine | Butacas numeradas | Fijo por sala y día | Conflictos a nivel de butaca concreta |

## Flujo principal (saga coreografiada)

1. El cliente pide `POST /reservas`. El `gateway` llama a `booking.ReservarEntradas`.
2. `booking`, en **una transacción**: descuenta aforo, crea la reserva `Pendiente` (caduca a los 10 minutos) y escribe `AsientosReservados` en la tabla *outbox*.
3. El relay publica el evento en el bus. `payments` lo consume e intenta el cobro.
4. Pago correcto: `PagoConfirmado`. `tickets` emite las entradas y publica `EntradaEmitida`; `booking` pasa la reserva a `Emitida`.
5. Pago rechazado: `PagoRechazado`. `booking` **compensa**: cancela la reserva y libera el aforo.
6. Si la reserva caduca antes de pagar: `booking` la marca `Expirada`, libera el aforo y publica `ReservaExpirada`.
7. `notifications` escucha `EntradaEmitida`, `PagoRechazado` y `ReservaExpirada`.

Eventos de dominio: `EspectaculoPublicado`, `AsientosReservados`, `PagoConfirmado`, `PagoRechazado`, `EntradaEmitida`, `ReservaExpirada`, `ReservaCancelada`.

## Estructura del repositorio

```
taquilla/
├── Cargo.toml                  # workspace
├── crates/
│   ├── domain/                 # tipos y reglas puras, sin I/O (módulos 02-08)
│   ├── events/                 # eventos de dominio y envoltorio (módulo 14)
│   └── proto/                  # .proto y código generado (módulo 13)
├── services/
│   ├── catalog/
│   ├── booking/
│   ├── gateway/
│   ├── payments/
│   ├── tickets/
│   └── notifications/
├── migrations/
├── docker-compose.yml          # Postgres, NATS, observabilidad
└── docs/
```

## Requisitos no funcionales (guían las decisiones)

- **Cero sobreventa**: nunca más entradas emitidas que aforo, ni con 1.000 compradores simultáneos.
- **Idempotencia**: reintentar una petición o reentregar un evento no duplica reservas ni entradas.
- **Consistencia eventual acotada**: toda reserva llega a un estado terminal (`Emitida`, `Cancelada` o `Expirada`) en menos de su tiempo de vida más un margen.
- **Trazabilidad**: un identificador de correlación atraviesa REST, gRPC y eventos.
- **Rendimiento medido**: objetivos de latencia y memoria definidos y comprobados en el módulo 17.

## Dependencias que irás incorporando

| Módulo | Crates principales |
|--------|--------------------|
| 02-08 | `uuid`, `chrono`, `serde`, `serde_json`, `thiserror`, `anyhow`, `proptest` (opcional) |
| 09 | `tokio`, `tokio-util`, `tracing` |
| 10 | `axum`, `tower`, `tower-http` |
| 11-12 | `sqlx` (Postgres), `testcontainers` (opcional) |
| 13 | `tonic`, `prost`, `tokio-stream`, `tonic-health` |
| 14 | `async-nats` (o `rdkafka`) |
| 15 | `hmac`, `sha2`, `hex`, `qrcode` |
| 16 | `tracing-subscriber`, `opentelemetry`, `metrics` |
| 17 | `criterion` |

## Definición de «terminado»

- [ ] Los seis servicios arrancan con `docker compose up`.
- [ ] Test de 1.000 compradores concurrentes sobre 100 plazas: exactamente 100 entradas.
- [ ] Un pago rechazado libera el aforo; una reserva caducada también.
- [ ] Reenviar el mismo evento dos veces no produce efectos duplicados.
- [ ] Una petición se puede seguir de extremo a extremo por su `correlation_id`.
- [ ] `cargo fmt --check`, `cargo clippy -- -D warnings` y `cargo test` pasan en CI.
- [ ] Informe de rendimiento con comparación frente a una versión equivalente en Java.
