//! Bookings: lines, totals and the pending → paid transition.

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
