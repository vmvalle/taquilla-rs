//! Tickets' part in the sale saga: `BookingPaid` → issue the tickets →
//! `TicketIssued`.

use std::sync::Arc;

use sqlx::PgConnection;
use taquilla_domain::clock::Clock;
use taquilla_domain::{BookingId, SessionId};
use taquilla_events::consumer::{Handler, HandlerError};
use taquilla_events::{DomainEvent, Envelope, outbox};
use uuid::Uuid;

/// Name of the durable consumer.
pub const CONSUMER: &str = "tickets";

/// What tickets listens to.
pub const SUBJECTS: [&str; 1] = ["taquilla.booking.booking_paid"];

/// The handler of the `tickets` consumer.
#[derive(Clone)]
pub struct TicketsHandler {
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for TicketsHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TicketsHandler").finish_non_exhaustive()
    }
}

impl TicketsHandler {
    /// A handler that dates its events with `clock`.
    #[must_use]
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock }
    }
}

/// Issues `quantity` tickets for a booking, **once**: tickets are numbered
/// per booking (`position`), and `(booking_id, position)` is unique, so a
/// second `BookingPaid` for the same booking inserts nothing.
///
/// Returns the new ticket ids, empty if they had been issued already.
///
/// # Errors
/// If the database fails.
pub async fn issue(
    tx: &mut PgConnection,
    booking: BookingId,
    session: SessionId,
    quantity: u32,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let ids: Vec<Uuid> = (0..quantity).map(|_| Uuid::new_v4()).collect();
    let positions: Vec<i32> = (1..=i32::try_from(quantity).unwrap_or(0)).collect();
    sqlx::query_scalar!(
        "insert into tickets (id, booking_id, session_id, position)
         select id, $2, $3, position from unnest($1::uuid[], $4::int4[]) as t (id, position)
         on conflict (booking_id, position) do nothing
         returning id",
        &ids,
        booking.as_uuid(),
        session.as_uuid(),
        &positions,
    )
    .fetch_all(&mut *tx)
    .await
}

impl Handler for TicketsHandler {
    async fn handle(
        &self,
        tx: &mut PgConnection,
        envelope: &Envelope<DomainEvent>,
    ) -> Result<(), HandlerError> {
        let DomainEvent::BookingPaid {
            booking_id,
            session_id,
            quantity,
        } = envelope.data
        else {
            return Ok(());
        };
        let tickets = issue(tx, booking_id, session_id, quantity).await?;
        if tickets.is_empty() {
            tracing::info!(booking = %booking_id, "tickets already issued");
            return Ok(());
        }
        tracing::info!(booking = %booking_id, tickets = tickets.len(), "tickets issued");
        let event = DomainEvent::TicketIssued {
            booking_id,
            tickets,
        };
        let envelope = Envelope::new(event, envelope.correlation_id.clone(), self.clock.now());
        outbox::enqueue(tx, &[envelope]).await?;
        Ok(())
    }
}
