//! Bookings: lines, totals and the booking life cycle.

use chrono::{DateTime, Utc};

/// One line of a booking: how many tickets of a zone, at which unit price.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookingLine {
    pub zone: String,
    pub quantity: u32,
    pub unit_price_cents: u64,
}

/// Total of a booking in cents.
///
/// Takes a *slice* (`&[BookingLine]`): a borrowed view of the lines. It
/// accepts a `&Vec<BookingLine>`, an array or a sub-range without copying
/// anything, and the caller keeps ownership.
///
/// ```
/// use taquilla_domain::booking::{BookingLine, total_cents};
///
/// let lines = vec![
///     BookingLine { zone: "floor".into(), quantity: 2, unit_price_cents: 4_500 },
///     BookingLine { zone: "stand".into(), quantity: 1, unit_price_cents: 3_000 },
/// ];
/// assert_eq!(total_cents(&lines), 12_000);
/// assert_eq!(lines.len(), 2); // still ours: it was only borrowed
/// ```
#[must_use]
pub fn total_cents(lines: &[BookingLine]) -> u64 {
    lines
        .iter()
        .map(|line| u64::from(line.quantity) * line.unit_price_cents)
        .sum()
}

/// Temporary identifier; becomes a `Uuid` newtype in module 05.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BookingId(pub u64);

/// A booking that has not been paid yet.
#[derive(Debug)]
pub struct PendingBooking {
    pub id: BookingId,
    pub lines: Vec<BookingLine>,
}

/// A booking that has been paid. It can only be obtained from
/// [`PendingBooking::pay`].
#[derive(Debug)]
pub struct PaidBooking {
    pub id: BookingId,
    pub lines: Vec<BookingLine>,
    pub total_cents: u64,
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
    /// use taquilla_domain::booking::{BookingId, PendingBooking};
    ///
    /// let pending = PendingBooking { id: BookingId(7), lines: Vec::new() };
    /// let paid = pending.pay();
    /// let again = pending.pay(); // error[E0382]: use of moved value
    /// ```
    #[must_use]
    pub fn pay(self) -> PaidBooking {
        let total_cents = total_cents(&self.lines);
        PaidBooking {
            id: self.id,
            lines: self.lines,
            total_cents,
        }
    }
}

/// Life cycle of a booking. Each state carries exactly the data that makes
/// sense in it: only a pending booking has an expiry date, only a cancelled
/// one has a reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookingStatus {
    Pending { expires_at: DateTime<Utc> },
    Paid,
    Issued { tickets: u32 },
    Expired,
    Cancelled { reason: String },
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
    pub from: &'static str,
    pub to: &'static str,
}

/// A booking with its current state.
///
/// `status` is private: the only way to change it is through the transition
/// methods, so an invalid state change cannot be written from outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booking {
    pub id: BookingId,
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
        if self.status.can_become(&next) {
            self.status = next; // the old state is dropped here
            Ok(())
        } else {
            Err(InvalidTransition {
                from: self.status.name(),
                to: next.name(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(zone: &str, quantity: u32, unit_price_cents: u64) -> BookingLine {
        BookingLine {
            zone: zone.to_owned(),
            quantity,
            unit_price_cents,
        }
    }

    #[test]
    fn total_of_several_lines() {
        let lines = [line("floor", 2, 4_500), line("stand", 3, 2_000)];
        assert_eq!(total_cents(&lines), 15_000);
    }

    #[test]
    fn total_of_no_lines_is_zero() {
        assert_eq!(total_cents(&[]), 0);
    }

    #[test]
    fn total_of_a_sub_slice() {
        let lines = [line("a", 1, 100), line("b", 1, 200), line("c", 1, 400)];
        assert_eq!(total_cents(&lines[1..]), 600);
    }

    fn at(hour: u32) -> DateTime<Utc> {
        use chrono::TimeZone;
        Utc.with_ymd_and_hms(2026, 12, 10, hour, 0, 0).unwrap()
    }

    fn booking_in(status: &BookingStatus) -> Booking {
        let mut booking = Booking::new(BookingId(1), Vec::new(), at(12));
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
        let mut booking = Booking::new(BookingId(9), Vec::new(), at(12));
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
        let booking = Booking::new(BookingId(1), Vec::new(), at(12));
        assert!(!booking.is_overdue(at(11)));
        assert!(booking.is_overdue(at(12)));
        assert!(booking.is_overdue(at(13)));
    }

    #[test]
    fn pay_keeps_id_and_lines() {
        let pending = PendingBooking {
            id: BookingId(42),
            lines: vec![line("floor", 2, 4_500)],
        };
        let lines_ptr = pending.lines.as_ptr();

        let paid = pending.pay();

        assert_eq!(paid.id, BookingId(42));
        assert_eq!(paid.total_cents, 9_000);
        // Moving a Vec moves three words (pointer, length, capacity): the
        // heap buffer with the lines is the very same one.
        assert_eq!(paid.lines.as_ptr(), lines_ptr);
    }
}
