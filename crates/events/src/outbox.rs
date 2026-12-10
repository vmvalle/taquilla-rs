//! The transactional outbox and its relay.
//!
//! "Save, then publish" loses events: the process can die between the two
//! steps, or the bus can be down. Instead the event is **inserted into the
//! `outbox` table in the same transaction** as the change it describes:
//! both are committed or neither is. A relay then copies pending rows to the
//! bus and marks them as published.

use std::future::Future;
use std::time::Duration;

use bytes::Bytes;
use sqlx::{PgConnection, PgPool};
use thiserror::Error;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::event::{DomainEvent, Envelope};

/// Adds events to the outbox, inside the caller's transaction.
///
/// All rows go in one statement (`unnest`), however many events there are.
///
/// # Errors
/// The database error, which makes the caller's transaction fail too.
pub async fn enqueue(
    tx: &mut PgConnection,
    events: &[Envelope<DomainEvent>],
) -> Result<(), sqlx::Error> {
    if events.is_empty() {
        return Ok(());
    }
    let mut ids = Vec::with_capacity(events.len());
    let mut subjects = Vec::with_capacity(events.len());
    let mut payloads = Vec::with_capacity(events.len());
    for event in events {
        ids.push(event.id);
        subjects.push(event.data.subject().to_owned());
        payloads
            .push(serde_json::to_value(event).map_err(|error| sqlx::Error::Encode(error.into()))?);
    }
    sqlx::query!(
        "insert into outbox (id, subject, payload)
         select * from unnest($1::uuid[], $2::text[], $3::jsonb[])",
        &ids,
        &subjects,
        &payloads,
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// A message ready for the bus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    /// The event id: the bus uses it to drop duplicates.
    pub id: Uuid,
    /// Where to publish.
    pub subject: String,
    /// The envelope as JSON.
    pub payload: Bytes,
}

/// The bus could not take a message.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("publish failed: {0}")]
pub struct PublishError(pub String);

/// Something that can publish messages and confirm they were stored.
///
/// A trait so that the relay can be tested without a running bus, and so
/// that a Kafka publisher could replace NATS without touching the relay.
pub trait Publisher: Send + Sync {
    /// Publishes one message and waits until the bus confirms it.
    fn publish(&self, message: Outgoing) -> impl Future<Output = Result<(), PublishError>> + Send;
}

/// Why a relay pass failed.
#[derive(Debug, Error)]
pub enum RelayError {
    /// Reading or marking the outbox failed.
    #[error("outbox database error")]
    Database(#[from] sqlx::Error),
    /// The bus refused a message; it stays pending.
    #[error(transparent)]
    Publish(#[from] PublishError),
    /// A stored payload is not valid JSON.
    #[error("invalid outbox payload")]
    Payload(#[from] serde_json::Error),
}

/// Publishes up to `batch` pending events, oldest first, and marks them.
///
/// `for update skip locked`: several relays (one per replica) take
/// different rows instead of waiting for each other.
///
/// If a publish fails, the pass **stops there**: what was published is
/// marked and committed, and the failed event and everything after it stay
/// pending, so a later event never overtakes an earlier one.
///
/// If the process dies after publishing but before the commit, those events
/// are published again on the next pass: delivery is **at least once**.
///
/// # Errors
/// [`RelayError`]; the events not marked stay pending for the next pass.
pub async fn publish_pending<P: Publisher + ?Sized>(
    pool: &PgPool,
    publisher: &P,
    batch: i64,
) -> Result<usize, RelayError> {
    let mut tx = pool.begin().await?;
    let rows = sqlx::query!(
        "select id, subject, payload
           from outbox
          where published_at is null
          order by seq
          limit $1
            for update skip locked",
        batch
    )
    .fetch_all(&mut *tx)
    .await?;

    let mut sent = Vec::with_capacity(rows.len());
    let mut failure = None;
    for row in rows {
        let message = Outgoing {
            id: row.id,
            subject: row.subject,
            payload: Bytes::from(serde_json::to_vec(&row.payload)?),
        };
        if let Err(error) = publisher.publish(message).await {
            failure = Some(error);
            break;
        }
        sent.push(row.id);
    }

    if !sent.is_empty() {
        sqlx::query!(
            "update outbox set published_at = now() where id = any($1)",
            &sent
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    match failure {
        Some(error) => Err(error.into()),
        None => Ok(sent.len()),
    }
}

/// Events written and not yet published.
///
/// # Errors
/// If the database fails.
pub async fn pending(pool: &PgPool) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"select count(*) as "pending!" from outbox where published_at is null"#
    )
    .fetch_one(pool)
    .await
}

/// Runs [`publish_pending`] every `period` until `token` is cancelled. A
/// full batch means more may be waiting, so it goes again at once.
pub async fn relay<P: Publisher>(
    pool: PgPool,
    publisher: P,
    period: Duration,
    token: CancellationToken,
) {
    const BATCH: i64 = 100;
    let mut ticker = tokio::time::interval(period);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = ticker.tick() => {
                loop {
                    match publish_pending(&pool, &publisher, BATCH).await {
                        Ok(count) => {
                            metrics::counter!("taquilla_outbox_published_total")
                                .increment(u64::try_from(count).unwrap_or(u64::MAX));
                            if usize::try_from(BATCH).is_ok_and(|batch| count < batch) {
                                break;
                            }
                        }
                        Err(error) => {
                            tracing::warn!(%error, "outbox relay failed; retrying on the next tick");
                            break;
                        }
                    }
                }
                // The most useful metric to spot a stuck relay: it should
                // stay near zero. If it grows, the bus is down or slow.
                if let Ok(pending) = pending(&pool).await {
                    metrics::gauge!("taquilla_outbox_pending")
                        .set(f64::from(u32::try_from(pending).unwrap_or(u32::MAX)));
                }
            }
            () = token.cancelled() => {
                tracing::info!("outbox relay stopped");
                break;
            }
        }
    }
}
