//! Bookings: lines, totals and the booking life cycle.

use chrono::{DateTime, Utc};

use crate::error::BookingError;
use crate::ids::BookingId;
use crate::money::Money;

/// One line of a booking: how many tickets of a zone, at which unit price.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookingLine {
    /// Zone the tickets are for.
    pub zone: String,
    /// Number of tickets.
    pub quantity: u32,
    /// Price of one ticket.
    pub unit_price: Money,
}

/// Total of a booking, or `None` if it does not fit in a [`Money`].
///
/// Takes a *slice* (`&[BookingLine]`): a borrowed view of the lines. It
/// accepts a `&Vec<BookingLine>`, an array or a sub-range without copying
/// anything, and the caller keeps ownership.
///
/// ```
/// use taquilla_domain::booking::{BookingLine, total};
/// use taquilla_domain::Money;
///
/// let lines = vec![
///     BookingLine { zone: "floor".into(), quantity: 2, unit_price: Money::from_cents(4_500) },
///     BookingLine { zone: "stand".into(), quantity: 1, unit_price: Money::from_cents(3_000) },
/// ];
/// assert_eq!(total(&lines), Some(Money::from_cents(12_000)));
/// assert_eq!(lines.len(), 2); // still ours: it was only borrowed
/// ```
#[must_use]
pub fn total(lines: &[BookingLine]) -> Option<Money> {
    // `try_fold` stops at the first `None`: checked arithmetic without loops.
    lines.iter().try_fold(Money::ZERO, |acc, line| {
        acc.checked_add(line.unit_price.checked_mul(line.quantity)?)
    })
}

/// A booking that has not been paid yet.
#[derive(Debug)]
pub struct PendingBooking {
    /// Identifier of the booking.
    pub id: BookingId,
    /// What was booked.
    pub lines: Vec<BookingLine>,
}

/// A booking that has been paid. It can only be obtained from
/// [`PendingBooking::pay`].
#[derive(Debug)]
pub struct PaidBooking {
    /// Identifier of the booking.
    pub id: BookingId,
    /// What was booked.
    pub lines: Vec<BookingLine>,
    /// Amount charged.
    pub total: Money,
}

impl PendingBooking {
    /// Pays the booking.
    ///
    /// Takes `self` **by value**: the pending booking is *moved* into the
    /// function and no longer exists for the caller. Paying twice is not a
    /// runtime error to check for, it is code that does not compile. The
    /// `lines` vector is moved too: its heap buffer is reused, not copied.
    ///
    /// ```compile_fail,E0382
    /// use taquilla_domain::booking::PendingBooking;
    /// use taquilla_domain::BookingId;
    ///
    /// let pending = PendingBooking { id: BookingId::from(uuid::Uuid::nil()), lines: Vec::new() };
    /// let paid = pending.pay();
    /// let again = pending.pay(); // error[E0382]: use of moved value
    /// ```
    ///
    /// # Errors
    /// [`BookingError::AmountOverflow`] if the total does not fit.
    pub fn pay(self) -> Result<PaidBooking, BookingError> {
        let total = total(&self.lines).ok_or(BookingError::AmountOverflow)?;
        Ok(PaidBooking {
            id: self.id,
            lines: self.lines,
            total,
        })
    }
}

/// Life cycle of a booking. Each state carries exactly the data that makes
/// sense in it: only a pending booking has an expiry date, only a cancelled
/// one has a reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookingStatus {
    /// Seats are held until `expires_at`; then the booking expires.
    Pending {
        /// When the hold ends if the booking is not paid.
        expires_at: DateTime<Utc>,
    },
    /// Paid, tickets not issued yet.
    Paid,
    /// Paid and with its tickets issued.
    Issued {
        /// Number of tickets issued.
        tickets: u32,
    },
    /// Not paid in time; the seats were released.
    Expired,
    /// Cancelled by the customer or the organizer.
    Cancelled {
        /// Why it was cancelled.
        reason: String,
    },
}

impl BookingStatus {
    /// Stable name of the state, without its data. `&'static str` because
    /// the names are literals compiled into the binary: no allocation.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Pending { .. } => "Pending",
            Self::Paid => "Paid",
            Self::Issued { .. } => "Issued",
            Self::Expired => "Expired",
            Self::Cancelled { .. } => "Cancelled",
        }
    }

    /// Terminal states accept no further transitions.
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Issued { .. } | Self::Expired | Self::Cancelled { .. }
        )
    }

    /// Checks that the life cycle allows going from `self` to `next`,
    /// without changing anything. For code that keeps the state somewhere
    /// else, like the booking service, which keeps it in PostgreSQL.
    ///
    /// # Errors
    /// [`InvalidTransition`] if the table below does not allow it.
    pub const fn check_transition(&self, next: &Self) -> Result<(), InvalidTransition> {
        if self.can_become(next) {
            Ok(())
        } else {
            Err(InvalidTransition {
                from: self.name(),
                to: next.name(),
            })
        }
    }

    /// The transition table of the domain, in one place.
    ///
    /// | From      | To                          |
    /// |-----------|-----------------------------|
    /// | Pending   | Paid, Expired, Cancelled    |
    /// | Paid      | Issued, Cancelled (refund)  |
    /// | terminal  | none                        |
    const fn can_become(&self, next: &Self) -> bool {
        matches!(
            (self, next),
            (
                Self::Pending { .. },
                Self::Paid | Self::Expired | Self::Cancelled { .. }
            ) | (Self::Paid, Self::Issued { .. } | Self::Cancelled { .. })
        )
    }
}

/// A transition that the life cycle does not allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("invalid transition from {from} to {to}")]
pub struct InvalidTransition {
    /// State the booking was in.
    pub from: &'static str,
    /// State that was requested.
    pub to: &'static str,
}

/// A booking with its current state.
///
/// `status` is private: the only way to change it is through the transition
/// methods, so an invalid state change cannot be written from outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booking {
    /// Identifier of the booking.
    pub id: BookingId,
    /// What was booked.
    pub lines: Vec<BookingLine>,
    status: BookingStatus,
}

impl Booking {
    /// Creates a pending booking that expires at `expires_at`.
    #[must_use]
    pub fn new(id: BookingId, lines: Vec<BookingLine>, expires_at: DateTime<Utc>) -> Self {
        Self {
            id,
            lines,
            status: BookingStatus::Pending { expires_at },
        }
    }

    /// Current state, borrowed.
    #[must_use]
    pub fn status(&self) -> &BookingStatus {
        &self.status
    }

    /// Whether the booking is pending and its expiry date has passed.
    /// `now` is a parameter, never `Utc::now()`, so tests control the clock.
    #[must_use]
    pub fn is_overdue(&self, now: DateTime<Utc>) -> bool {
        matches!(self.status, BookingStatus::Pending { expires_at } if expires_at <= now)
    }

    /// Pending → Paid.
    ///
    /// # Errors
    /// [`InvalidTransition`] if the booking is not pending.
    pub fn mark_paid(&mut self) -> Result<(), InvalidTransition> {
        self.transition(BookingStatus::Paid)
    }

    /// Pending → Expired.
    ///
    /// # Errors
    /// [`InvalidTransition`] if the booking is not pending.
    pub fn expire(&mut self) -> Result<(), InvalidTransition> {
        self.transition(BookingStatus::Expired)
    }

    /// Pending or Paid → Cancelled.
    ///
    /// # Errors
    /// [`InvalidTransition`] if the booking is already in a terminal state.
    pub fn cancel(&mut self, reason: impl Into<String>) -> Result<(), InvalidTransition> {
        self.transition(BookingStatus::Cancelled {
            reason: reason.into(),
        })
    }

    /// Paid → Issued.
    ///
    /// # Errors
    /// [`InvalidTransition`] if the booking has not been paid.
    pub fn mark_issued(&mut self, tickets: u32) -> Result<(), InvalidTransition> {
        self.transition(BookingStatus::Issued { tickets })
    }

    fn transition(&mut self, next: BookingStatus) -> Result<(), InvalidTransition> {
        self.status.check_transition(&next)?;
        self.status = next; // the old state is dropped here
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(zone: &str, quantity: u32, cents: i64) -> BookingLine {
        BookingLine {
            zone: zone.to_owned(),
            quantity,
            unit_price: Money::from_cents(cents),
        }
    }

    fn id(n: u128) -> BookingId {
        BookingId::from(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn total_of_several_lines() {
        let lines = [line("floor", 2, 4_500), line("stand", 3, 2_000)];
        assert_eq!(total(&lines), Some(Money::from_cents(15_000)));
    }

    #[test]
    fn total_of_no_lines_is_zero() {
        assert_eq!(total(&[]), Some(Money::ZERO));
    }

    #[test]
    fn total_of_a_sub_slice() {
        let lines = [line("a", 1, 100), line("b", 1, 200), line("c", 1, 400)];
        assert_eq!(total(&lines[1..]), Some(Money::from_cents(600)));
    }

    fn at(hour: u32) -> DateTime<Utc> {
        use chrono::TimeZone;
        Utc.with_ymd_and_hms(2026, 12, 10, hour, 0, 0).unwrap()
    }

    fn booking_in(status: &BookingStatus) -> Booking {
        let mut booking = Booking::new(id(1), Vec::new(), at(12));
        booking.status = status.clone();
        booking
    }

    fn apply(booking: &mut Booking, target: &BookingStatus) -> Result<(), InvalidTransition> {
        match target {
            BookingStatus::Pending { .. } => booking.transition(target.clone()),
            BookingStatus::Paid => booking.mark_paid(),
            BookingStatus::Issued { tickets } => booking.mark_issued(*tickets),
            BookingStatus::Expired => booking.expire(),
            BookingStatus::Cancelled { reason } => booking.cancel(reason.as_str()),
        }
    }

    /// One assertion per cell of the transition table (5 × 5).
    #[test]
    fn transition_table() {
        let states = [
            BookingStatus::Pending { expires_at: at(12) },
            BookingStatus::Paid,
            BookingStatus::Issued { tickets: 2 },
            BookingStatus::Expired,
            BookingStatus::Cancelled {
                reason: "refund".into(),
            },
        ];
        let allowed = [
            ("Pending", "Paid"),
            ("Pending", "Expired"),
            ("Pending", "Cancelled"),
            ("Paid", "Issued"),
            ("Paid", "Cancelled"),
        ];
        for from in &states {
            for to in &states {
                let mut booking = booking_in(from);
                let result = apply(&mut booking, to);
                let expected_ok = allowed.contains(&(from.name(), to.name()));
                if expected_ok {
                    assert_eq!(result, Ok(()), "{} -> {}", from.name(), to.name());
                    assert_eq!(booking.status(), to);
                } else {
                    assert_eq!(
                        result,
                        Err(InvalidTransition {
                            from: from.name(),
                            to: to.name()
                        }),
                        "{} -> {}",
                        from.name(),
                        to.name()
                    );
                    assert_eq!(booking.status(), from, "state unchanged after an error");
                }
            }
        }
    }

    #[test]
    fn happy_path_pending_paid_issued() {
        let mut booking = Booking::new(id(9), Vec::new(), at(12));
        booking.mark_paid().unwrap();
        booking.mark_issued(3).unwrap();
        assert!(matches!(
            booking.status(),
            BookingStatus::Issued { tickets: 3 }
        ));
        assert!(booking.status().is_terminal());
    }

    #[test]
    fn overdue_depends_on_the_injected_clock() {
        let booking = Booking::new(id(1), Vec::new(), at(12));
        assert!(!booking.is_overdue(at(11)));
        assert!(booking.is_overdue(at(12)));
        assert!(booking.is_overdue(at(13)));
    }

    #[test]
    fn total_detects_overflow() {
        let lines = [line("a", 2, i64::MAX)];
        assert_eq!(total(&lines), None);
        let pending = PendingBooking {
            id: id(1),
            lines: lines.to_vec(),
        };
        assert_eq!(pending.pay().unwrap_err(), BookingError::AmountOverflow);
    }

    #[test]
    fn pay_keeps_id_and_lines() {
        let pending = PendingBooking {
            id: id(42),
            lines: vec![line("floor", 2, 4_500)],
        };
        let lines_ptr = pending.lines.as_ptr();

        let paid = pending.pay().unwrap();

        assert_eq!(paid.id, id(42));
        assert_eq!(paid.total, Money::from_cents(9_000));
        // Moving a Vec moves three words (pointer, length, capacity): the
        // heap buffer with the lines is the very same one.
        assert_eq!(paid.lines.as_ptr(), lines_ptr);
    }
}
