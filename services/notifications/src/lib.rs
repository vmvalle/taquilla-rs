//! Notifications service: the last link of the sale saga. It tells the
//! buyer how their booking ended.
//!
//! Sending real e-mail is out of the course's scope: each notice is logged
//! and stored in `notifications`, which is what a test or a support agent
//! reads. A mailer (for example with `lettre`) would go in [`notify`].

use sqlx::PgConnection;
use taquilla_domain::BookingId;
use taquilla_events::consumer::{Handler, HandlerError};
use taquilla_events::{DomainEvent, Envelope};

/// Name of the durable consumer.
pub const CONSUMER: &str = "notifications";

/// What notifications listens to.
pub const SUBJECTS: [&str; 4] = [
    "taquilla.tickets.ticket_issued",
    "taquilla.booking.booking_cancelled",
    "taquilla.booking.booking_expired",
    "taquilla.payments.payment_refunded",
];

/// The notice for an event, if the buyer must hear about it.
///
/// A pure function: what to say is decided here, how to send it in
/// [`notify`]. No personal data travels in the events, so the message names
/// the booking and nothing else.
#[must_use]
pub fn notice(event: &DomainEvent) -> Option<(BookingId, &'static str, String)> {
    match event {
        DomainEvent::TicketIssued {
            booking_id,
            tickets,
        } => Some((
            *booking_id,
            "tickets_ready",
            format!("Tus {} entradas están listas.", tickets.len()),
        )),
        DomainEvent::BookingCancelled { booking_id, reason } => Some((
            *booking_id,
            "booking_cancelled",
            match reason {
                Some(reason) => format!("Tu reserva se ha cancelado ({reason})."),
                None => "Tu reserva se ha cancelado.".into(),
            },
        )),
        DomainEvent::BookingExpired { booking_id } => Some((
            *booking_id,
            "booking_expired",
            "Tu reserva ha caducado porque el pago no llegó a tiempo.".into(),
        )),
        DomainEvent::PaymentRefunded {
            booking_id,
            amount_cents,
        } => Some((
            *booking_id,
            "payment_refunded",
            format!(
                "Te hemos devuelto {},{:02} €.",
                amount_cents / 100,
                amount_cents % 100
            ),
        )),
        _ => None,
    }
}

/// Records and logs a notice.
///
/// # Errors
/// If the database fails.
pub async fn notify(
    tx: &mut PgConnection,
    booking: BookingId,
    kind: &str,
    message: &str,
) -> Result<(), sqlx::Error> {
    tracing::info!(%booking, kind, message, "notice sent");
    sqlx::query!(
        "insert into notifications (booking_id, kind, message) values ($1, $2, $3)",
        booking.as_uuid(),
        kind,
        message,
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}

/// The handler of the `notifications` consumer.
#[derive(Debug, Clone, Copy, Default)]
pub struct NotificationsHandler;

impl Handler for NotificationsHandler {
    async fn handle(
        &self,
        tx: &mut PgConnection,
        envelope: &Envelope<DomainEvent>,
    ) -> Result<(), HandlerError> {
        if let Some((booking, kind, message)) = notice(&envelope.data) {
            notify(tx, booking, kind, &message).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn notices_name_the_booking_and_nothing_else() {
        let booking = BookingId::from(Uuid::from_u128(1));
        let refund = DomainEvent::PaymentRefunded {
            booking_id: booking,
            amount_cents: 4_505,
        };
        assert_eq!(
            notice(&refund),
            Some((
                booking,
                "payment_refunded",
                "Te hemos devuelto 45,05 €.".into()
            ))
        );
        let paid = DomainEvent::BookingPaid {
            booking_id: booking,
            session_id: taquilla_domain::SessionId::from(Uuid::from_u128(2)),
            quantity: 2,
        };
        assert_eq!(notice(&paid), None, "an intermediate step is not news");
    }
}
