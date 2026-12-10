//! What happened, and the envelope it travels in.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use taquilla_domain::show::{Show, ShowKind};
use taquilla_domain::{BookingId, SessionId, ShowId};
use uuid::Uuid;

/// Version of the payload schema. Raised when the **meaning** of an event
/// changes; adding an optional field does not need it.
pub const SCHEMA_VERSION: u16 = 1;

/// Metadata around an event, the same for every kind of event.
///
/// Generic over the payload: `Envelope<DomainEvent>` on the bus, but a test
/// or a tool could wrap anything serializable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope<T> {
    /// Unique per event. Consumers remember it to ignore duplicates, and
    /// `JetStream` uses it to drop republished copies.
    pub id: Uuid,
    /// [`SCHEMA_VERSION`] when it was written.
    pub version: u16,
    /// The `x-correlation-id` of the request that caused it, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
    /// When it happened.
    pub occurred_at: DateTime<Utc>,
    /// The event itself.
    pub data: T,
}

impl<T> Envelope<T> {
    /// A new envelope with a fresh id and the current schema version.
    #[must_use]
    pub fn new(data: T, correlation_id: Option<String>, occurred_at: DateTime<Utc>) -> Self {
        Self {
            id: Uuid::new_v4(),
            version: SCHEMA_VERSION,
            correlation_id,
            occurred_at,
            data,
        }
    }
}

/// Everything Taquilla announces on the bus.
///
/// In JSON the variant goes in `"type"` and its fields in `"data"`
/// (*adjacent tagging*, the same as `Capacity` in chapter 06):
/// `{"type": "booking_expired", "data": {"booking_id": "..."}}`. The Java
/// equivalent is Jackson's `@JsonTypeInfo` plus `@JsonSubTypes`; here the
/// compiler knows every subtype, so a `match` must handle them all.
///
/// Events carry the minimum a consumer needs, not a snapshot of the whole
/// entity: a snapshot would tie every consumer to the producer's model.
/// `ShowPublished` carries a little more than an id because booking keeps
/// its own copy of what it sells (*event-carried state transfer*).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum DomainEvent {
    /// A show was published in the catalog.
    ShowPublished {
        /// The show.
        show_id: ShowId,
        /// What booking needs to sell each session. Added in 1.2.0:
        /// `default` reads older events, which only had the id, as an empty
        /// list.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sessions: Vec<PublishedSession>,
    },
    /// Places were held for a booking; payment can start.
    SeatsReserved {
        /// The booking.
        booking_id: BookingId,
        /// Its session.
        session_id: SessionId,
        /// Places held.
        quantity: u32,
        /// Amount to charge, in euro cents.
        amount_cents: i64,
        /// End of the hold. Added after the first version: `default` lets
        /// older events without it still be read (as `None`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expires_at: Option<DateTime<Utc>>,
    },
    /// The payment of a booking went through.
    PaymentConfirmed {
        /// The booking.
        booking_id: BookingId,
    },
    /// The payment of a booking was refused.
    PaymentRejected {
        /// The booking.
        booking_id: BookingId,
        /// Why, as given by the payment provider.
        reason: String,
    },
    /// The tickets of a paid booking were issued.
    TicketIssued {
        /// The booking.
        booking_id: BookingId,
        /// One id per ticket.
        tickets: Vec<Uuid>,
    },
    /// A booking was not paid in time and gave its places back.
    BookingExpired {
        /// The booking.
        booking_id: BookingId,
    },
    /// A booking was cancelled and gave its places back.
    BookingCancelled {
        /// The booking.
        booking_id: BookingId,
        /// Why, when the system cancelled it (a rejected payment). Added in
        /// chapter 15 as an optional field, so events written before still
        /// read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// A booking was paid in time: its tickets can be issued. Carries what
    /// the tickets service needs, so it does not have to ask booking.
    BookingPaid {
        /// The booking.
        booking_id: BookingId,
        /// Its session.
        session_id: SessionId,
        /// Tickets to issue.
        quantity: u32,
    },
    /// A payment arrived for a booking that had already expired or been
    /// cancelled: the money must go back.
    RefundRequested {
        /// The booking.
        booking_id: BookingId,
    },
    /// The payment of a booking was returned.
    PaymentRefunded {
        /// The booking.
        booking_id: BookingId,
        /// Amount returned, in euro cents.
        amount_cents: i64,
    },
}

/// One session of a published show, as booking needs it to sell places:
/// how many there are, at what price, and the kind of show for the pricing
/// policy. Nothing about the layout, the date or the venue, which booking
/// does not use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedSession {
    /// The session.
    pub session_id: SessionId,
    /// Kind of its show.
    pub kind: ShowKind,
    /// Places for sale.
    pub capacity: u32,
    /// Base price of a ticket, in euro cents.
    pub price_cents: i64,
}

impl PublishedSession {
    /// Every session of `show`.
    #[must_use]
    pub fn of(show: &Show) -> Vec<Self> {
        show.sessions
            .iter()
            .map(|session| Self {
                session_id: session.id,
                kind: show.kind,
                capacity: session.capacity.total(),
                price_cents: session.price.cents(),
            })
            .collect()
    }
}

impl DomainEvent {
    /// The `ShowPublished` event of `show`, with every session.
    ///
    /// ```
    /// # use taquilla_domain::show::{Capacity, Session, Show, ShowKind};
    /// # use taquilla_domain::{Money, SessionId, ShowId};
    /// # use taquilla_events::DomainEvent;
    /// # use uuid::Uuid;
    /// let show = Show {
    ///     id: ShowId::from(Uuid::nil()),
    ///     title: "Jazz".into(),
    ///     kind: ShowKind::Concert,
    ///     city: "Madrid".into(),
    ///     venue: "Sala Galileo".into(),
    ///     description: None,
    ///     sessions: vec![Session {
    ///         id: SessionId::from(Uuid::nil()),
    ///         starts_at: chrono::DateTime::UNIX_EPOCH,
    ///         price: Money::from_cents(2_000),
    ///         capacity: Capacity::General { capacity: 300 },
    ///     }],
    /// };
    /// let DomainEvent::ShowPublished { sessions, .. } = DomainEvent::show_published(&show) else {
    ///     unreachable!()
    /// };
    /// assert_eq!(sessions[0].capacity, 300);
    /// assert_eq!(sessions[0].price_cents, 2_000);
    /// ```
    #[must_use]
    pub fn show_published(show: &Show) -> Self {
        Self::ShowPublished {
            show_id: show.id,
            sessions: PublishedSession::of(show),
        }
    }

    /// Subject on the bus: `taquilla.<service>.<event>`. Consumers subscribe
    /// to exact subjects or to patterns like `taquilla.booking.>`.
    #[must_use]
    pub const fn subject(&self) -> &'static str {
        match self {
            Self::ShowPublished { .. } => "taquilla.catalog.show_published",
            Self::SeatsReserved { .. } => "taquilla.booking.seats_reserved",
            Self::PaymentConfirmed { .. } => "taquilla.payments.payment_confirmed",
            Self::PaymentRejected { .. } => "taquilla.payments.payment_rejected",
            Self::TicketIssued { .. } => "taquilla.tickets.ticket_issued",
            Self::BookingExpired { .. } => "taquilla.booking.booking_expired",
            Self::BookingCancelled { .. } => "taquilla.booking.booking_cancelled",
            Self::BookingPaid { .. } => "taquilla.booking.booking_paid",
            Self::RefundRequested { .. } => "taquilla.booking.refund_requested",
            Self::PaymentRefunded { .. } => "taquilla.payments.payment_refunded",
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use serde_json::json;

    use super::*;

    fn booking() -> BookingId {
        BookingId::from(Uuid::from_u128(7))
    }

    #[test]
    fn round_trips_through_json() {
        let at = Utc.with_ymd_and_hms(2027, 1, 1, 12, 0, 0).unwrap();
        let envelope = Envelope::new(
            DomainEvent::SeatsReserved {
                booking_id: booking(),
                session_id: SessionId::from(Uuid::from_u128(9)),
                quantity: 2,
                amount_cents: 1_800,
                expires_at: Some(at),
            },
            Some("corr-1".into()),
            at,
        );
        let json = serde_json::to_string(&envelope).unwrap();
        let back: Envelope<DomainEvent> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, envelope);
    }

    #[test]
    fn uses_adjacent_tagging() {
        let event = DomainEvent::BookingExpired {
            booking_id: booking(),
        };
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            json!({ "type": "booking_expired", "data": { "booking_id": booking() } })
        );
    }

    /// An event written before `expires_at` existed, and before envelopes
    /// had a correlation id, is still readable.
    #[test]
    fn reads_an_older_event_without_the_new_optional_fields() {
        let old = json!({
            "id": "00000000-0000-0000-0000-000000000001",
            "version": 1,
            "occurred_at": "2027-01-01T12:00:00Z",
            "data": {
                "type": "seats_reserved",
                "data": {
                    "booking_id": booking(),
                    "session_id": "00000000-0000-0000-0000-000000000009",
                    "quantity": 2,
                    "amount_cents": 1800
                }
            }
        });
        let envelope: Envelope<DomainEvent> = serde_json::from_value(old).unwrap();
        assert_eq!(envelope.correlation_id, None);
        assert!(matches!(
            envelope.data,
            DomainEvent::SeatsReserved {
                expires_at: None,
                quantity: 2,
                ..
            }
        ));
    }

    /// A `ShowPublished` written before 1.2.0 only had the id.
    #[test]
    fn reads_an_older_show_published_without_sessions() {
        let old = json!({ "type": "show_published", "data": { "show_id": booking() } });
        let event: DomainEvent = serde_json::from_value(old).unwrap();
        assert!(
            matches!(event, DomainEvent::ShowPublished { sessions, .. } if sessions.is_empty())
        );
    }

    #[test]
    fn an_unknown_event_type_is_an_error() {
        let unknown = json!({ "type": "show_exploded", "data": {} });
        assert!(serde_json::from_value::<DomainEvent>(unknown).is_err());
    }

    #[test]
    fn subjects_name_the_producing_service() {
        let event = DomainEvent::PaymentConfirmed {
            booking_id: booking(),
        };
        assert_eq!(event.subject(), "taquilla.payments.payment_confirmed");
    }
}
