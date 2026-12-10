//! Idempotent consumers with retries and a dead-letter queue.

use std::future::Future;
use std::time::Duration;

use async_nats::HeaderMap;
use async_nats::jetstream::{self, AckKind, consumer::PullConsumer};
use futures_util::StreamExt;
use sqlx::{PgConnection, PgPool};
use thiserror::Error;
use tokio_util::sync::CancellationToken;
use tracing::Instrument;

use crate::bus::DLQ_PREFIX;
use crate::event::{DomainEvent, Envelope};

/// The error a handler may return. Boxed because each handler fails in its
/// own way and the consumer only needs to log it and retry.
pub type HandlerError = Box<dyn std::error::Error + Send + Sync>;

/// The business effect of an event, applied inside the transaction that also
/// records the event as processed.
pub trait Handler: Send + Sync {
    /// Applies `envelope`. Runs at most once per event and consumer.
    fn handle(
        &self,
        tx: &mut PgConnection,
        envelope: &Envelope<DomainEvent>,
    ) -> impl Future<Output = Result<(), HandlerError>> + Send;

    /// How many events [`run`] may handle at the same time. One by default:
    /// events are then applied in the order they arrive.
    ///
    /// A handler that waits on something slow (payments calls an external
    /// gateway) raises it, and gives up that order: two events of the same
    /// booking may then be applied in either order, so its effects must not
    /// depend on it. Each event in progress holds a database connection, so
    /// keep it below the size of the pool.
    fn concurrency(&self) -> usize {
        1
    }
}

/// What [`process`] did with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// First time: the effect was applied.
    Applied,
    /// Seen before: nothing was done.
    Duplicate,
}

/// Why an event could not be processed; it will be retried.
#[derive(Debug, Error)]
pub enum ProcessError {
    /// The database failed.
    #[error("database error")]
    Database(#[from] sqlx::Error),
    /// The handler failed.
    #[error("handler failed: {0}")]
    Handler(HandlerError),
}

/// Applies an event **once** for `consumer`.
///
/// The event id is inserted into `processed_events` in the same transaction
/// as the effect. If it was already there (`on conflict do nothing` touched
/// no row), the event is a duplicate and the transaction commits without
/// doing anything. If the handler fails, the transaction rolls back, the id
/// is not recorded, and a redelivery will try again.
///
/// Remembering the **id** is what makes this safe; checking the current
/// state instead (`if status == pending`) breaks when events arrive out of
/// order.
///
/// # Errors
/// [`ProcessError`]; nothing is recorded.
pub async fn process<H: Handler + ?Sized>(
    pool: &PgPool,
    consumer: &str,
    envelope: &Envelope<DomainEvent>,
    handler: &H,
) -> Result<Outcome, ProcessError> {
    let mut tx = pool.begin().await?;
    let first_time = sqlx::query!(
        "insert into processed_events (consumer, event_id) values ($1, $2)
         on conflict do nothing",
        consumer,
        envelope.id,
    )
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if !first_time {
        return Ok(Outcome::Duplicate);
    }
    handler
        .handle(&mut tx, envelope)
        .await
        .map_err(ProcessError::Handler)?;
    tx.commit().await?;
    Ok(Outcome::Applied)
}

/// How many times to try a message and how long to wait between tries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Deliveries before the message goes to the dead-letter queue.
    pub max_deliveries: u64,
    /// Wait after the first failure; it doubles after each one.
    pub first_backoff: Duration,
    /// Longest wait.
    pub max_backoff: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_deliveries: 5,
            first_backoff: Duration::from_millis(500),
            max_backoff: Duration::from_secs(30),
        }
    }
}

/// What to do with a delivered message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Processed (or a duplicate): acknowledge.
    Ack,
    /// Failed, but may work later: ask for redelivery after a delay.
    Retry(Duration),
    /// Retrying cannot help, or it was tried enough: dead-letter it.
    DeadLetter(String),
}

impl RetryPolicy {
    /// The decision for a message delivered `delivered` times (from 1)
    /// whose processing ended with `result`.
    ///
    /// ```
    /// use std::time::Duration;
    /// use taquilla_events::consumer::{RetryPolicy, Verdict};
    ///
    /// let policy = RetryPolicy::default();
    /// assert_eq!(policy.verdict(&Err("boom".into()), 1), Verdict::Retry(Duration::from_millis(500)));
    /// assert_eq!(policy.verdict(&Err("boom".into()), 2), Verdict::Retry(Duration::from_secs(1)));
    /// assert!(matches!(policy.verdict(&Err("boom".into()), 5), Verdict::DeadLetter(_)));
    /// assert_eq!(policy.verdict(&Ok(()), 3), Verdict::Ack);
    /// ```
    #[must_use]
    pub fn verdict(&self, result: &Result<(), String>, delivered: u64) -> Verdict {
        match result {
            Ok(()) => Verdict::Ack,
            Err(reason) if delivered >= self.max_deliveries => {
                Verdict::DeadLetter(format!("failed {delivered} times, last error: {reason}"))
            }
            Err(_) => {
                let exponent = u32::try_from(delivered.saturating_sub(1)).unwrap_or(u32::MAX);
                let backoff = self
                    .first_backoff
                    .saturating_mul(2_u32.saturating_pow(exponent));
                Verdict::Retry(backoff.min(self.max_backoff))
            }
        }
    }
}

/// Consumes messages until `token` is cancelled.
///
/// - Unreadable message (bad JSON, unknown event): dead-letter at once,
///   since retrying cannot fix it.
/// - Handler or database failure: `nak` with a growing delay, and
///   dead-letter after `policy.max_deliveries`.
/// - Success or duplicate: `ack`.
///
/// A message that keeps failing never blocks the others: it waits for its
/// redelivery while the next ones are processed.
///
/// Up to [`Handler::concurrency`] messages are handled at once. They are
/// **concurrent, not parallel**: `for_each_concurrent` polls all their
/// futures from this one task, so while one waits for the database or for a
/// payment, another makes progress. Nothing is spawned, which is why the
/// futures can borrow `pool` and `handler`.
///
/// When `token` is cancelled no new message is taken, and the ones in
/// progress finish before this returns.
///
/// # Errors
/// If the message stream cannot be opened.
pub async fn run<H: Handler>(
    js: &jetstream::Context,
    consumer: PullConsumer,
    name: &str,
    pool: &PgPool,
    handler: &H,
    policy: RetryPolicy,
    token: CancellationToken,
) -> Result<(), async_nats::Error> {
    let messages = consumer.messages().await?;
    messages
        .take_until(token.cancelled())
        .for_each_concurrent(handler.concurrency().max(1), |next| async move {
            match next {
                Ok(message) => receive(js, &message, name, pool, handler, policy).await,
                Err(error) => {
                    tracing::warn!(%error, consumer = name, "cannot receive a message");
                }
            }
        })
        .await;
    tracing::info!(consumer = name, "consumer stopped");
    Ok(())
}

/// Reads one message and settles it inside a span that names the event.
async fn receive<H: Handler>(
    js: &jetstream::Context,
    message: &jetstream::Message,
    name: &str,
    pool: &PgPool,
    handler: &H,
    policy: RetryPolicy,
) {
    let parsed = serde_json::from_slice::<Envelope<DomainEvent>>(&message.payload);
    // Everything logged while this message is handled, here and in the
    // handler, carries these fields: the correlation id of the original
    // HTTP request travels inside the envelope and is restored here.
    // `display` borrows the values: a span that no subscriber records
    // costs no `String`.
    let envelope = parsed.as_ref().ok();
    let event_id = envelope.map(|envelope| tracing::field::display(envelope.id));
    let correlation_id = envelope
        .and_then(|envelope| envelope.correlation_id.as_deref())
        .unwrap_or("-");
    let span = tracing::info_span!(
        "event",
        consumer = name,
        subject = %message.subject,
        event_id,
        correlation_id,
    );
    settle(js, message, parsed, name, pool, handler, policy)
        .instrument(span)
        .await;
}

/// Processes one message and answers `JetStream`: `ack`, `nak` or `term`.
async fn settle<H: Handler>(
    js: &jetstream::Context,
    message: &jetstream::Message,
    parsed: Result<Envelope<DomainEvent>, serde_json::Error>,
    name: &str,
    pool: &PgPool,
    handler: &H,
    policy: RetryPolicy,
) {
    let delivered = message
        .info()
        .map_or(1, |info| u64::try_from(info.delivered).unwrap_or(1));

    let result = match parsed {
        Err(error) => Err(Failure::Unprocessable(format!(
            "unreadable message: {error}"
        ))),
        Ok(envelope) => match process(pool, name, &envelope, handler).await {
            Ok(outcome) => {
                tracing::info!(?outcome, "event processed");
                count(name, outcome_label(outcome));
                Ok(())
            }
            Err(error) => Err(Failure::Retryable(error.to_string())),
        },
    };

    let verdict = match result {
        Ok(()) => Verdict::Ack,
        Err(Failure::Unprocessable(reason)) => Verdict::DeadLetter(reason),
        Err(Failure::Retryable(reason)) => policy.verdict(&Err(reason), delivered),
    };
    let acked = match verdict {
        Verdict::Ack => message.ack().await,
        Verdict::Retry(delay) => {
            tracing::warn!(delivered, ?delay, "event failed; it will be retried");
            count(name, "retried");
            message.ack_with(AckKind::Nak(Some(delay))).await
        }
        Verdict::DeadLetter(reason) => {
            tracing::error!(reason, "message sent to the dead-letter queue");
            count(name, "dead_lettered");
            let mut headers = HeaderMap::new();
            headers.insert("Taquilla-Dlq-Reason", reason.as_str());
            headers.insert("Taquilla-Original-Subject", message.subject.as_str());
            let dlq = format!("{DLQ_PREFIX}.{name}");
            match js
                .publish_with_headers(dlq, headers, message.payload.clone())
                .await
            {
                // `Term`: never deliver this message again.
                Ok(_) => message.ack_with(AckKind::Term).await,
                // The DLQ is not reachable: let it be redelivered.
                Err(error) => {
                    tracing::error!(%error, "cannot publish to the dead-letter queue");
                    return;
                }
            }
        }
    };
    if let Err(error) = acked {
        tracing::warn!(%error, "cannot acknowledge a message");
    }
}

/// `taquilla_events_total{consumer, outcome}`: how many messages each
/// consumer applied, skipped as duplicates, retried or dead-lettered.
fn count(consumer: &str, outcome: &'static str) {
    metrics::counter!("taquilla_events_total", "consumer" => consumer.to_owned(), "outcome" => outcome)
        .increment(1);
}

const fn outcome_label(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Applied => "applied",
        Outcome::Duplicate => "duplicate",
    }
}

/// Why a message failed, which decides whether retrying makes sense.
enum Failure {
    /// Retrying cannot help.
    Unprocessable(String),
    /// May work on a later delivery.
    Retryable(String),
}
