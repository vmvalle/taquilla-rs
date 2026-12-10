//! Control flow: `if` as an expression, `loop`, `while`, `for` over ranges
//! and collections, labelled loops and `match`.

/// Price band for a customer's age, with `match` over ranges.
///
/// `match` must cover every possible value: remove the `_` arm and the code
/// no longer compiles, because ages from 18 to 64 would be missing.
///
/// ```
/// use taquilla_basics::control_flow::age_band;
/// assert_eq!(age_band(1), "baby");
/// assert_eq!(age_band(15), "child");
/// assert_eq!(age_band(40), "adult");
/// assert_eq!(age_band(70), "senior");
/// ```
#[must_use]
pub const fn age_band(age: u8) -> &'static str {
    match age {
        0..=2 => "baby",
        3..=17 => "child",
        65.. => "senior",
        _ => "adult",
    }
}

/// Index of the first free seat of a row, where `true` means taken.
///
/// `loop` repeats until a `break`, and `break` can carry the value of the
/// whole loop.
///
/// ```
/// use taquilla_basics::control_flow::first_free_seat;
/// assert_eq!(first_free_seat(&[true, true, false, true]), Some(2));
/// assert_eq!(first_free_seat(&[true, true]), None);
/// ```
#[must_use]
pub fn first_free_seat(row: &[bool]) -> Option<usize> {
    let mut seat = 0;
    loop {
        if seat == row.len() {
            break None;
        }
        if !row[seat] {
            break Some(seat);
        }
        seat += 1;
    }
}

/// How many customers of a queue can be served, in order, with `stock`
/// tickets. Each element is how many tickets that customer wants.
///
/// `while` runs while its condition holds.
///
/// ```
/// use taquilla_basics::control_flow::customers_served;
/// assert_eq!(customers_served(10, &[4, 4, 4]), 2);
/// assert_eq!(customers_served(0, &[1]), 0);
/// ```
#[must_use]
pub fn customers_served(stock: u32, queue: &[u32]) -> usize {
    let mut left = stock;
    let mut served = 0;
    while served < queue.len() && queue[served] <= left {
        left -= queue[served];
        served += 1;
    }
    served
}

/// Labels for the seats of a row: `["F1", "F2", ...]`.
///
/// `1..=count` is an inclusive range; `1..count` would leave out `count`.
///
/// ```
/// use taquilla_basics::control_flow::row_labels;
/// assert_eq!(row_labels('F', 3), ["F1", "F2", "F3"]);
/// ```
#[must_use]
pub fn row_labels(row: char, count: u16) -> Vec<String> {
    let mut labels = Vec::with_capacity(usize::from(count));
    for number in 1..=count {
        labels.push(format!("{row}{number}"));
    }
    labels
}

/// First two free seats side by side in a seating plan, as
/// `(row, first seat)`. Each row is a slice where `true` means taken.
///
/// The label `'rows` lets the inner `break` leave both loops at once,
/// like a labelled `break` in Java.
///
/// ```
/// use taquilla_basics::control_flow::first_free_pair;
/// let plan: [&[bool]; 2] = [&[true, false, true], &[false, true, false, false]];
/// assert_eq!(first_free_pair(&plan), Some((1, 2)));
/// ```
#[must_use]
pub fn first_free_pair(plan: &[&[bool]]) -> Option<(usize, usize)> {
    let mut found = None;
    'rows: for (row, seats) in plan.iter().enumerate() {
        for seat in 1..seats.len() {
            if !seats[seat - 1] && !seats[seat] {
                found = Some((row, seat - 1));
                break 'rows;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_edges() {
        assert_eq!(age_band(2), "baby");
        assert_eq!(age_band(3), "child");
        assert_eq!(age_band(64), "adult");
        assert_eq!(age_band(65), "senior");
    }

    #[test]
    fn empty_row_has_no_free_seat() {
        assert_eq!(first_free_seat(&[]), None);
    }

    #[test]
    fn queue_stops_at_the_first_customer_that_does_not_fit() {
        assert_eq!(customers_served(5, &[2, 4, 1]), 1);
    }

    #[test]
    fn full_plan_has_no_pair() {
        let plan: [&[bool]; 1] = [&[true, false, true]];
        assert_eq!(first_free_pair(&plan), None);
    }
}
