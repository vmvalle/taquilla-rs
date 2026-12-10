# 14 · Eventos de dominio y bus de mensajes

**Fase D · Sistema distribuido** · Tiempo estimado: 12-14 h (dos semanas) · Dificultad para un dev Java: ★★★

## Objetivo

Publicar y consumir eventos de dominio con garantías razonables: serialización de enums con serde, bus con NATS JetStream, patrón *transactional outbox*, entrega *al menos una vez* y consumidores idempotentes.

## Conexión con Taquilla

El flujo de venta atraviesa `booking`, `payments`, `tickets` y `notifications`. Si cada paso llamara al siguiente por red, un fallo intermedio dejaría reservas a medias. Con eventos, `booking` anota en su propia base de datos qué ha ocurrido y otros servicios reaccionan. Este módulo construye esa tubería; el siguiente la usa para la saga completa.

## Lectura mínima

1. Documentación de [`async-nats`](https://docs.rs/async-nats) (JetStream: streams, consumidores *pull*, *ack*) y [NATS by Example](https://natsbyexample.com).
2. Patrón [Transactional Outbox](https://microservices.io/patterns/data/transactional-outbox.html).
3. Guía de serde sobre representación de enums: *internally*, *adjacently* y *externally tagged*.
4. Repasa el módulo 09 (canales y apagado ordenado) y la sección de `SKIP LOCKED` del módulo 12.
5. Alternativa con Kafka: README de [`rust-rdkafka`](https://github.com/fede1024/rust-rdkafka).

## Puente desde Java

| Java | Rust |
|------|------|
| Spring Cloud Stream / Spring Kafka | `async-nats` o `rdkafka` directamente, con tus propios *traits* |
| Jackson `@JsonTypeInfo` / `@JsonSubTypes` | `#[serde(tag = "tipo", content = "datos")]` en un `enum` |
| `@KafkaListener` | Bucle `while let Some(msg) = flujo.next().await` en una tarea |
| Debezium / outbox con CDC | Relay propio con `SELECT ... FOR UPDATE SKIP LOCKED` |
| `@Transactional` con publicación | Insertar en `outbox` dentro de la **misma** transacción SQL |
| Consumer group | Consumidor duradero (*durable*) de JetStream |

**NATS JetStream o Kafka.** El plan usa NATS JetStream por sencillez operativa y cliente asíncrono puro Rust. Kafka es adecuado si ya lo operas y necesitas retención larga y reproducción masiva; `rdkafka` envuelve la biblioteca C `librdkafka` (más dependencias de compilación). Usa como clave de partición el `sesion_id` para preservar orden por sesión. Los patrones de este módulo valen para ambos.

## Concepto → Taquilla

Crate `taquilla-events`: sobre y catálogo de eventos.

```rust
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sobre<T> {
    pub id: Uuid,              // identificador único: base de la idempotencia
    pub version: u16,          // versión del esquema del payload
    pub correlation_id: Uuid,  // viaja desde la petición REST original
    pub ocurrido_en: chrono::DateTime<chrono::Utc>,
    pub datos: T,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tipo", content = "datos")]
pub enum EventoDominio {
    EspectaculoPublicado { espectaculo_id: Uuid },
    AsientosReservados { reserva_id: Uuid, sesion_id: Uuid, cantidad: u32, importe_centimos: i64 },
    PagoConfirmado { reserva_id: Uuid },
    PagoRechazado { reserva_id: Uuid, motivo: String },
    EntradaEmitida { reserva_id: Uuid, entradas: Vec<Uuid> },
    ReservaExpirada { reserva_id: Uuid },
    ReservaCancelada { reserva_id: Uuid },
}

impl EventoDominio {
    /// Tema del bus: `taquilla.<servicio>.<evento>`
    pub fn tema(&self) -> &'static str {
        match self {
            Self::EspectaculoPublicado { .. } => "taquilla.catalog.espectaculo_publicado",
            Self::AsientosReservados { .. } => "taquilla.booking.asientos_reservados",
            Self::PagoConfirmado { .. } => "taquilla.payments.pago_confirmado",
            Self::PagoRechazado { .. } => "taquilla.payments.pago_rechazado",
            Self::EntradaEmitida { .. } => "taquilla.tickets.entrada_emitida",
            Self::ReservaExpirada { .. } => "taquilla.booking.reserva_expirada",
            Self::ReservaCancelada { .. } => "taquilla.booking.reserva_cancelada",
        }
    }
}
```

Reglas de evolución de eventos: añadir campos opcionales (`#[serde(default)]`) es compatible; renombrar o eliminar, no. Incrementa `version` cuando cambie el significado.

**Outbox.** Dentro de la misma transacción que cambia el estado:

```rust
pub async fn encolar(
    tx: &mut sqlx::PgConnection,
    sobre: &Sobre<EventoDominio>,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "insert into outbox (id, subject, payload) values ($1, $2, $3)",
        sobre.id,
        sobre.datos.tema(),
        serde_json::to_value(sobre).expect("serializable")
    )
    .execute(tx)
    .await?;
    Ok(())
}
```

Si la transacción se revierte, el evento no existe. Si se confirma, está garantizado en la tabla aunque el bus esté caído.

**Relay.** Tarea que vacía la tabla hacia el bus:

```rust
pub async fn relay(pool: PgPool, js: async_nats::jetstream::Context, token: CancellationToken) {
    let mut tic = tokio::time::interval(Duration::from_millis(200));
    loop {
        tokio::select! {
            _ = tic.tick() => {
                if let Err(e) = publicar_pendientes(&pool, &js).await {
                    tracing::error!(error = %e, "relay falló, se reintentará");
                }
            }
            _ = token.cancelled() => break,
        }
    }
}

async fn publicar_pendientes(pool: &PgPool, js: &Context) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    let filas = sqlx::query!(
        "select id, subject, payload from outbox
          where publicado_en is null
          order by creado_en
          limit 100
          for update skip locked"
    )
    .fetch_all(&mut *tx)
    .await?;

    for f in filas {
        let bytes = serde_json::to_vec(&f.payload)?;
        // doble await: enviar y esperar la confirmación del servidor
        js.publish(f.subject, bytes.into()).await?.await?;
        sqlx::query!("update outbox set publicado_en = now() where id = $1", f.id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}
```

`SKIP LOCKED` permite varias réplicas del relay sin pisarse. Si el servicio cae entre `publish` y `commit`, el evento se reenviará: **entrega al menos una vez**.

**Consumidor idempotente.** Tabla de control y procesado dentro de una transacción:

```sql
create table eventos_procesados (
    consumidor text not null,
    evento_id  uuid not null,
    procesado_en timestamptz not null default now(),
    primary key (consumidor, evento_id)
);
```

```rust
async fn manejar(pool: &PgPool, sobre: Sobre<EventoDominio>) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    let nuevo = sqlx::query!(
        "insert into eventos_procesados (consumidor, evento_id) values ($1, $2)
         on conflict do nothing",
        "payments", sobre.id
    )
    .execute(&mut *tx)
    .await?
    .rows_affected() == 1;

    if nuevo {
        aplicar(&mut tx, &sobre.datos).await?; // el efecto de negocio
    } // si ya estaba, es un duplicado: se confirma sin hacer nada
    tx.commit().await?;
    Ok(())
}
```

Consumidor *pull* duradero con JetStream (contrasta las firmas con la versión de `async-nats` que uses):

```rust
use async_nats::jetstream::{self, consumer::pull};
use futures_util::StreamExt;

let js = jetstream::new(async_nats::connect(url).await?);
js.get_or_create_stream(jetstream::stream::Config {
    name: "TAQUILLA".into(),
    subjects: vec!["taquilla.>".into()],
    ..Default::default()
}).await?;

let stream = js.get_stream("TAQUILLA").await?;
let consumidor = stream
    .get_or_create_consumer("payments", pull::Config {
        durable_name: Some("payments".into()),
        filter_subject: "taquilla.booking.asientos_reservados".into(),
        ..Default::default()
    })
    .await?;

let mut mensajes = consumidor.messages().await?;
while let Some(msg) = mensajes.next().await {
    let msg = msg?;
    match serde_json::from_slice::<Sobre<EventoDominio>>(&msg.payload) {
        Ok(sobre) => match manejar(&pool, sobre).await {
            Ok(()) => msg.ack().await.map_err(|e| anyhow::anyhow!(e))?,
            Err(e) => { tracing::warn!(error = %e, "fallo, se reintentará"); /* nak o dejar caducar */ }
        },
        Err(e) => { tracing::error!(error = %e, "mensaje ilegible"); /* term: no sirve reintentar */ }
    }
}
```

Política de fallos: reintentos con *backoff* y límite de entregas; los mensajes que lo superan van a un tema de «cartas muertas» (`taquilla.dlq.<consumidor>`) para inspección manual.

## Entregable

1. Crate `taquilla-events` con `Sobre<T>` y `EventoDominio`, con tests de ida y vuelta JSON (incluido un JSON «antiguo» sin un campo opcional nuevo).
2. NATS con JetStream en `docker-compose.yml` y el *stream* `TAQUILLA`.
3. `booking`: cada cambio de estado de la reserva escribe su evento en `outbox` en la misma transacción. Test: si la transacción falla, no queda fila en `outbox`.
4. Relay con apagado ordenado. Test: con el bus parado, los eventos se acumulan; al arrancarlo, se publican en orden.
5. Un consumidor de ejemplo con idempotencia: publica el mismo evento dos veces y comprueba que el efecto ocurre una sola vez.
6. Un mensaje malformado y uno que siempre falla acaban en la cola de cartas muertas sin bloquear al resto.
7. `git tag m14`.

## Autoevaluación

- [ ] Explicas qué problema resuelve el *outbox* que no resuelve «guardar y luego publicar».
- [ ] Sabes por qué el sistema ofrece entrega *al menos una vez* y no *exactamente una vez*, y cómo se compensa.
- [ ] Diferencias orden global, orden por clave y ausencia de orden, y sabes qué necesita cada consumidor.
- [ ] Sabes cuándo conviene `ack`, `nak` o terminar un mensaje.
- [ ] Puedes añadir un evento nuevo tocando solo el enum y sus consumidores interesados.

## Trampas habituales

- Publicar en el bus dentro de la transacción de base de datos «para ir más rápido»: rompe la atomicidad.
- Idempotencia basada en el estado actual (`if estado == X`) sin guardar el identificador del evento: falla con reordenaciones.
- Eventos que son «una foto de toda la entidad»: acoplan a los consumidores con tu modelo interno. Incluye lo mínimo necesario.
- Esquemas sin versión: el primer cambio rompe a todos.

---

Anterior: [13 · gRPC con Tonic](13-grpc-tonic.md) · [Índice](README.md) · Siguiente: [15 · Saga y servicios consumidores](15-saga-servicios.md)
