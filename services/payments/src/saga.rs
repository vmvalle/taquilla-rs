//! Payments' part in the sale saga.
//!
//! | Event                                  | Action                         | Publishes |
//! |----------------------------------------|--------------------------------|-----------|
//! | `SeatsReserved`                        | charge through the gateway     | `PaymentConfirmed` or `PaymentRejected` |
//! | `RefundRequested`, `BookingCancelled`  | return a confirmed charge      | `PaymentRefunded` |

use std::sync::Arc;
use std::time::Duration;

use sqlx::{PgConnection, PgPool};
use taquilla_domain::clock::Clock;
use taquilla_domain::{BookingId, Money};
use taquilla_events::consumer::{Handler, HandlerError};
use taquilla_events::{DomainEvent, Envelope, outbox};
use thiserror::Error;

use crate::gateway::{PaymentError, PaymentGateway, charge_with_timeout};

/// Name of the durable consumer.
pub const CONSUMER: &str = "payments";

/// What payments listens to.
pub const SUBJECTS: [&str; 3] = [
    "taquilla.booking.seats_reserved",
    "taquilla.booking.refund_requested",
    "taquilla.booking.booking_cancelled",
];

/// Why a charge must be tried again later.
#[derive(Debug, Error)]
pub enum ChargeError {
    /// The database failed.
    #[error("database error")]
    Database(#[from] sqlx::Error),
    /// The gateway did not answer in time. Nothing was recorded, so the
    /// redelivery charges again; a real provider receives the booking id as
    /// its idempotency key and does not charge twice.
    #[error("the payment gateway did not answer in time")]
    Timeout,
}

/// The handler of the `payments` consumer.
pub struct PaymentsHandler<G> {
    gateway: G,
    timeout: Duration,
    clock: Arc<dyn Clock>,
    concurrency: usize,
}

impl<G> std::fmt::Debug for PaymentsHandler<G> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaymentsHandler")
            .field("timeout", &self.timeout)
            .field("concurrency", &self.concurrency)
            .finish_non_exhaustive()
    }
}

impl<G: PaymentGateway> PaymentsHandler<G> {
    /// Charges through `gateway`, giving up on a charge after `timeout`.
    pub fn new(gateway: G, timeout: Duration, clock: Arc<dyn Clock>) -> Self {
        Self {
            gateway,
            timeout,
            clock,
            concurrency: 1,
        }
    }

    /// Lets the consumer handle up to `concurrency` events at once. A
    /// charge spends its time waiting for the gateway, so one at a time
    /// caps the service at a handful of payments per second. Safe here
    /// because each booking has its own `charges` row, and a refund that
    /// overtakes its charge is asked for again by booking when the late
    /// `PaymentConfirmed` reaches a cancelled booking.
    #[must_use]
    pub fn with_concurrency(mut self, concurrency: usize) -> Self {
        self.concurrency = concurrency;
        self
    }

    /// Charges a booking **once**, even if `SeatsReserved` arrives twice
    /// with different event ids: the charge row is keyed by booking.
    async fn charge(
        &self,
        tx: &mut PgConnection,
        booking_id: BookingId,
        amount_cents: i64,
        correlation_id: Option<String>,
    ) -> Result<(), ChargeError> {
        // The row goes in first. A concurrent duplicate waits on it and then
        // inserts nothing; if the charge fails, the rollback removes it.
        let fresh = sqlx::query!(
            "insert into charges (booking_id, amount_cents, status) values ($1, $2, 'confirmed')
             on conflict (booking_id) do nothing",
            booking_id.as_uuid(),
            amount_cents,
        )
        .execute(&mut *tx)
        .await?
        .rows_affected()
            == 1;
        if !fresh {
            tracing::info!(booking = %booking_id, "already charged");
            return Ok(());
        }

        let amount = Money::from_cents(amount_cents);
        let event = match charge_with_timeout(&self.gateway, booking_id, amount, self.timeout).await
        {
            Ok(_payment) => DomainEvent::PaymentConfirmed { booking_id },
            Err(PaymentError::Rejected) => {
                sqlx::query!(
                    "update charges set status = 'rejected' where booking_id = $1",
                    booking_id.as_uuid()
                )
                .execute(&mut *tx)
                .await?;
                DomainEvent::PaymentRejected {
                    booking_id,
                    reason: PaymentError::Rejected.to_string(),
                }
            }
            Err(PaymentError::Timeout) => return Err(ChargeError::Timeout),
        };
        self.announce(tx, event, correlation_id).await
    }

    /// Returns a confirmed charge, once. A booking that was never charged,
    /// was rejected or was already refunded needs nothing.
    async fn refund(
        &self,
        tx: &mut PgConnection,
        booking_id: BookingId,
        correlation_id: Option<String>,
    ) -> Result<(), ChargeError> {
        let refunded = sqlx::query_scalar!(
            "update charges set status = 'refunded', refunded_at = now()
              where booking_id = $1 and status = 'confirmed'
          returning amount_cents",
            booking_id.as_uuid()
        )
        .fetch_optional(&mut *tx)
        .await?;
        let Some(amount_cents) = refunded else {
            return Ok(());
        };
        tracing::info!(booking = %booking_id, amount_cents, "charge refunded");
        let event = DomainEvent::PaymentRefunded {
            booking_id,
            amount_cents,
        };
        self.announce(tx, event, correlation_id).await
    }

    async fn announce(
        &self,
        tx: &mut PgConnection,
        event: DomainEvent,
        correlation_id: Option<String>,
    ) -> Result<(), ChargeError> {
        let envelope = Envelope::new(event, correlation_id, self.clock.now());
        outbox::enqueue(tx, &[envelope]).await?;
        Ok(())
    }
}

impl<G: PaymentGateway> Handler for PaymentsHandler<G> {
    async fn handle(
        &self,
        tx: &mut PgConnection,
        envelope: &Envelope<DomainEvent>,
    ) -> Result<(), HandlerError> {
        let correlation_id = envelope.correlation_id.clone();
        match &envelope.data {
            DomainEvent::SeatsReserved {
                booking_id,
                amount_cents,
                ..
            } => {
                self.charge(tx, *booking_id, *amount_cents, correlation_id)
                    .await?;
            }
            DomainEvent::RefundRequested { booking_id }
            | DomainEvent::BookingCancelled { booking_id, .. } => {
                self.refund(tx, *booking_id, correlation_id).await?;
            }
            _ => {}
        }
        Ok(())
    }

    fn concurrency(&self) -> usize {
        self.concurrency
    }
}

/// The charge of a booking, for tests and support: amount and status.
///
/// # Errors
/// If the database fails.
pub async fn charge_of(
    pool: &PgPool,
    booking: BookingId,
) -> Result<Option<(i64, String)>, sqlx::Error> {
    let row = sqlx::query!(
        "select amount_cents, status from charges where booking_id = $1",
        booking.as_uuid()
    )
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|row| (row.amount_cents, row.status)))
}
