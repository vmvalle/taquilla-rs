//! The booking life cycle as a *typestate*: the state is part of the type.
//!
//! [`crate::booking::Booking`] checks transitions at run time and returns an
//! error. Here an invalid transition does not exist as a method, so it is a
//! compile error. Compare both in chapter 03:
//!
//! * use the enum when the state comes from outside (a database row, an
//!   event) and must be inspected at run time, or when bookings in different
//!   states live in the same collection;
//! * use the typestate when a piece of code drives the whole flow and you
//!   want the compiler to forbid steps out of order.
//!
//! ```compile_fail,E0599
//! use chrono::{TimeZone, Utc};
//! use taquilla_domain::BookingId;
//! use taquilla_domain::typestate::TypedBooking;
//!
//! let pending = TypedBooking::new(BookingId::from(uuid::Uuid::nil()), Vec::new(), Utc.timestamp_opt(0, 0).unwrap());
//! pending.issue(2); // error[E0599]: no method named `issue` for `TypedBooking<Pending>`
//! ```

use chrono::{DateTime, Utc};

use crate::BookingId;
use crate::booking::BookingLine;

mod sealed {
    /// Private supertrait: no crate outside this one can add new states.
    pub trait Sealed {}
}

/// Marker trait implemented only by the five states below.
pub trait State: sealed::Sealed {}

/// Waiting for payment until `expires_at`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pending {
    /// When the hold ends.
    pub expires_at: DateTime<Utc>,
}

/// Paid, tickets not issued yet. A zero-sized type: it costs no memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paid;

/// Tickets issued (terminal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Issued {
    /// Number of tickets issued.
    pub tickets: u32,
}

/// Not paid in time (terminal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expired;

/// Cancelled or refunded (terminal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cancelled {
    /// Why it was cancelled.
    pub reason: String,
}

impl sealed::Sealed for Pending {}
impl sealed::Sealed for Paid {}
impl sealed::Sealed for Issued {}
impl sealed::Sealed for Expired {}
impl sealed::Sealed for Cancelled {}
impl State for Pending {}
impl State for Paid {}
impl State for Issued {}
impl State for Expired {}
impl State for Cancelled {}

/// A booking whose state `S` is known at compile time.
#[derive(Debug)]
pub struct TypedBooking<S: State> {
    /// Identifier of the booking.
    pub id: BookingId,
    /// What was booked.
    pub lines: Vec<BookingLine>,
    state: S,
}

impl<S: State> TypedBooking<S> {
    /// The data of the current state.
    pub fn state(&self) -> &S {
        &self.state
    }

    /// Moves id and lines into a booking with a new state. No allocation:
    /// the `Vec` buffer travels with the value.
    fn into_state<T: State>(self, state: T) -> TypedBooking<T> {
        TypedBooking {
            id: self.id,
            lines: self.lines,
            state,
        }
    }
}

impl TypedBooking<Pending> {
    /// Creates a pending booking.
    #[must_use]
    pub fn new(id: BookingId, lines: Vec<BookingLine>, expires_at: DateTime<Utc>) -> Self {
        Self {
            id,
            lines,
            state: Pending { expires_at },
        }
    }

    /// Pending → Paid.
    #[must_use]
    pub fn pay(self) -> TypedBooking<Paid> {
        self.into_state(Paid)
    }

    /// Pending → Expired.
    #[must_use]
    pub fn expire(self) -> TypedBooking<Expired> {
        self.into_state(Expired)
    }

    /// Pending → Cancelled.
    #[must_use]
    pub fn cancel(self, reason: impl Into<String>) -> TypedBooking<Cancelled> {
        self.into_state(Cancelled {
            reason: reason.into(),
        })
    }
}

impl TypedBooking<Paid> {
    /// Paid → Issued.
    #[must_use]
    pub fn issue(self, tickets: u32) -> TypedBooking<Issued> {
        self.into_state(Issued { tickets })
    }

    /// Paid → Cancelled (refund).
    #[must_use]
    pub fn refund(self, reason: impl Into<String>) -> TypedBooking<Cancelled> {
        self.into_state(Cancelled {
            reason: reason.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn five() -> BookingId {
        BookingId::from(uuid::Uuid::from_u128(5))
    }

    fn pending() -> TypedBooking<Pending> {
        TypedBooking::new(five(), Vec::new(), Utc.timestamp_opt(1_000, 0).unwrap())
    }

    #[test]
    fn happy_path() {
        let issued = pending().pay().issue(4);
        assert_eq!(issued.state().tickets, 4);
        assert_eq!(issued.id, five());
    }

    #[test]
    fn refund_after_payment() {
        let cancelled = pending().pay().refund("customer request");
        assert_eq!(cancelled.state().reason, "customer request");
    }

    #[test]
    fn expire_and_cancel_from_pending() {
        assert_eq!(*pending().expire().state(), Expired);
        assert_eq!(pending().cancel("x").state().reason, "x");
    }

    #[test]
    fn marker_states_cost_no_memory() {
        use std::mem::size_of;
        assert_eq!(size_of::<Paid>(), 0);
        assert_eq!(
            size_of::<TypedBooking<Paid>>(),
            size_of::<(BookingId, Vec<BookingLine>)>()
        );
    }
}
