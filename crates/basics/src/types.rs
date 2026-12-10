//! Scalar and compound types: integers and overflow, floats, `bool`, `char`,
//! tuples and arrays, and conversions between numbers.

/// A seat as a tuple: row letter and seat number, such as `('F', 12)`.
///
/// `type` only gives a name to an existing type, like a `typedef`; it does
/// not create a new one.
pub type Seat = (char, u16);

/// Tickets sold on each day of a week, Monday first.
///
/// The length is part of an array's type: `[u32; 7]` and `[u32; 6]` are
/// different types, and the array lives on the stack.
pub type WeeklySales = [u32; 7];

/// Formats a seat as `"F-12"`.
///
/// ```
/// use taquilla_basics::types::seat_label;
/// assert_eq!(seat_label(('F', 12)), "F-12");
/// ```
#[must_use]
pub fn seat_label(seat: Seat) -> String {
    let (row, number) = seat;
    format!("{row}-{number}")
}

/// Zero-based index of a row letter: `'A'` is 0, `'B'` is 1...
///
/// A `char` is a Unicode scalar value (4 bytes), not a UTF-16 unit as in
/// Java. `u32::from` converts it without loss.
///
/// ```
/// use taquilla_basics::types::row_index;
/// assert_eq!(row_index('A'), Some(0));
/// assert_eq!(row_index('F'), Some(5));
/// assert_eq!(row_index('ñ'), None);
/// ```
#[must_use]
pub fn row_index(row: char) -> Option<u32> {
    if row.is_ascii_uppercase() {
        Some(u32::from(row) - u32::from('A'))
    } else {
        None
    }
}

/// Weekly total and the day with most sales (0 = Monday).
///
/// The total is a `u64`: seven `u32` could overflow a `u32`. `u64::from`
/// widens without loss; Rust never widens numbers implicitly.
///
/// ```
/// use taquilla_basics::types::weekly_summary;
/// let sales = [120, 80, 95, 110, 300, 450, 200];
/// assert_eq!(weekly_summary(&sales), (1_355, 5));
/// ```
#[must_use]
pub fn weekly_summary(sales: &WeeklySales) -> (u64, usize) {
    let mut total: u64 = 0;
    let mut best_day = 0;
    for (day, &sold) in sales.iter().enumerate() {
        total += u64::from(sold);
        if sold > sales[best_day] {
            best_day = day;
        }
    }
    (total, best_day)
}

/// Adds sold tickets to a counter that cannot go past `u16::MAX`.
///
/// Integer overflow panics in debug builds and wraps around in release
/// builds. `checked_add` makes the limit explicit: it returns `None` instead.
///
/// ```
/// use taquilla_basics::types::add_sold;
/// assert_eq!(add_sold(100, 20), Some(120));
/// assert_eq!(add_sold(u16::MAX, 1), None);
/// ```
#[must_use]
pub const fn add_sold(sold: u16, extra: u16) -> Option<u16> {
    sold.checked_add(extra)
}

/// Seats still free, never below zero, even if more were sold than built.
///
/// `saturating_sub` stops at the type's limit instead of overflowing.
///
/// ```
/// use taquilla_basics::types::seats_left;
/// assert_eq!(seats_left(300, 120), 180);
/// assert_eq!(seats_left(300, 310), 0);
/// ```
#[must_use]
pub const fn seats_left(capacity: u32, sold: u32) -> u32 {
    capacity.saturating_sub(sold)
}

/// Average rating of a show, from 1 to 5 stars. `None` if nobody rated it.
///
/// Floats are fine for statistics, never for money (see `Money` in
/// chapter 03). `u32::try_from` converts the `usize` length and fails if it
/// does not fit, where `as` would silently truncate.
///
/// ```
/// use taquilla_basics::types::average_rating;
/// assert_eq!(average_rating(&[5, 4, 4, 3]), Some(4.0));
/// assert_eq!(average_rating(&[]), None);
/// ```
#[must_use]
pub fn average_rating(stars: &[u8]) -> Option<f64> {
    let count = u32::try_from(stars.len()).ok().filter(|&n| n > 0)?;
    let mut sum = 0.0;
    for &star in stars {
        sum += f64::from(star);
    }
    Some(sum / f64::from(count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuple_fields_by_position() {
        let seat: Seat = ('B', 7);
        assert_eq!(seat.0, 'B');
        assert_eq!(seat.1, 7);
    }

    #[test]
    fn first_best_day_wins_a_tie() {
        assert_eq!(weekly_summary(&[5, 9, 9, 1, 0, 0, 0]), (24, 1));
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn as_truncates_silently() {
        let big: u32 = 300;
        assert_eq!(big as u8, 44);
        assert!(u8::try_from(big).is_err());
    }
}
