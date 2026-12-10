//! Variables: immutable by default, `mut` as the exception, shadowing,
//! `const` and `static`.

/// Most tickets a single order may contain.
///
/// A `const` has no address of its own: the compiler copies its value
/// wherever it is used, like a `static final` primitive in Java. The type
/// is mandatory.
pub const MAX_TICKETS_PER_ORDER: u32 = 8;

/// Name printed on every receipt.
///
/// A `static` is one value at one fixed address for the whole program.
/// Prefer `const` unless you need that single address.
pub static BOX_OFFICE_NAME: &str = "Taquilla";

/// Adds up the seats of every row of a venue.
///
/// `total` changes inside the loop, so it needs `mut`. Without it the
/// compiler rejects `total += seats` (error E0384).
///
/// ```
/// use taquilla_basics::variables::total_seats;
/// assert_eq!(total_seats(&[20, 22, 24]), 66);
/// ```
#[must_use]
pub fn total_seats(rows: &[u32]) -> u32 {
    let mut total = 0;
    for seats in rows {
        total += seats;
    }
    total
}

/// Parses the quantity a customer typed, such as `" 3 "`.
///
/// Shadowing: each `let quantity` declares a new variable that hides the
/// previous one, so the name can go from the raw text to the trimmed text
/// to a number without inventing `quantityStr` or `quantityInt`.
///
/// ```
/// use taquilla_basics::variables::parse_quantity;
/// assert_eq!(parse_quantity(" 3 "), Some(3));
/// assert_eq!(parse_quantity("0"), None);
/// assert_eq!(parse_quantity("nine"), None);
/// ```
#[must_use]
pub fn parse_quantity(input: &str) -> Option<u32> {
    let quantity = input.trim();
    let quantity: u32 = match quantity.parse() {
        Ok(number) => number,
        Err(_) => return None,
    };
    if quantity == 0 || quantity > MAX_TICKETS_PER_ORDER {
        None
    } else {
        Some(quantity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_venue_has_no_seats() {
        assert_eq!(total_seats(&[]), 0);
    }

    #[test]
    fn quantity_respects_the_limit() {
        assert_eq!(parse_quantity("8"), Some(MAX_TICKETS_PER_ORDER));
        assert_eq!(parse_quantity("9"), None);
        assert_eq!(parse_quantity("-1"), None);
    }

    #[test]
    fn statics_and_consts_are_plain_values() {
        assert_eq!(BOX_OFFICE_NAME.len(), 8);
        // Checked while compiling: a `const` block runs in the compiler.
        const { assert!(MAX_TICKETS_PER_ORDER > 0) };
    }
}
