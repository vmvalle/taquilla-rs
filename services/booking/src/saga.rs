//! Booking's part in the sale saga: it reacts to the catalog, payments and
//! tickets.
//!
//! | Event                | Action                                          |
//! |----------------------|-------------------------------------------------|
//! | `ShowPublished`      | adds its sessions to booking's own [`inventory`]                |
//! | `PaymentConfirmed`   | pending → paid (`BookingPaid`), or a refund if it came too late |
//! | `PaymentRejected`    | **compensation**: cancel and give the places back |
//! | `TicketIssued`       | paid → issued                                   |

use std::sync::Arc;

use sqlx::PgConnection;
use taquilla_domain::BookingError;
use taquilla_domain::clock::Clock;
use taquilla_events::consumer::{Handler, HandlerError};
use taquilla_events::{DomainEvent, Envelope};

use crate::inventory;
use crate::store::{Settlement, cancel_in, issue_in, settle_payment};

/// Name of the durable consumer.
pub const CONSUMER: &str = "booking";

/// What booking listens to.
pub const SUBJECTS: [&str; 4] = [
    "taquilla.catalog.show_published",
    "taquilla.payments.payment_confirmed",
    "taquilla.payments.payment_rejected",
    "taquilla.tickets.ticket_issued",
];

/// The handler of the `booking` consumer.
#[derive(Clone)]
pub struct BookingHandler {
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for BookingHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BookingHandler").finish_non_exhaustive()
    }
}

impl BookingHandler {
    /// A handler that dates its decisions with `clock`.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock }
    }

    async fn apply(
        &self,
        tx: &mut PgConnection,
        envelope: &Envelope<DomainEvent>,
    ) -> Result<(), BookingError> {
        let now = self.clock.now();
        let correlation_id = envelope.correlation_id.clone();
        match &envelope.data {
            DomainEvent::ShowPublished { show_id, sessions } => {
                let added = inventory::stock(tx, sessions).await?;
                tracing::info!(show = %show_id, added, "sessions in stock");
                Ok(())
            }
            DomainEvent::PaymentConfirmed { booking_id } => {
                let settlement = settle_payment(tx, *booking_id, now, correlation_id).await?;
                if settlement == Settlement::RefundRequested {
                    tracing::warn!(booking = %booking_id, "late payment: refund requested");
                }
                Ok(())
            }
            DomainEvent::PaymentRejected { booking_id, reason } => {
                let reason = Some(reason.clone());
                match cancel_in(tx, *booking_id, now, correlation_id, reason).await {
                    // Already cancelled or expired: the places are already
                    // back, so the compensation has nothing left to do.
                    Ok(_) | Err(BookingError::InvalidTransition(_)) => Ok(()),
                    Err(error) => Err(error),
                }
            }
            DomainEvent::TicketIssued { booking_id, .. } => {
                match issue_in(tx, *booking_id).await {
                    Ok(()) => Ok(()),
                    // Issued twice (a duplicate), or for a booking cancelled
                    // after it was paid: nothing to change here.
                    Err(BookingError::InvalidTransition(transition)) => {
                        if transition.from != "Issued" {
                            tracing::warn!(booking = %booking_id, from = transition.from, "tickets issued for a booking that cannot take them");
                        }
                        Ok(())
                    }
                    Err(error) => Err(error),
                }
            }
            // Not one of ours: the consumer only subscribes to `SUBJECTS`,
            // but a `match` must cover every variant anyway.
            _ => Ok(()),
        }
    }
}

impl Handler for BookingHandler {
    async fn handle(
        &self,
        tx: &mut PgConnection,
        envelope: &Envelope<DomainEvent>,
    ) -> Result<(), HandlerError> {
        Ok(self.apply(tx, envelope).await?)
    }
}
