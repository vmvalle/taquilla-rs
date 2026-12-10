//! Functions, statements and expressions.
//!
//! The body of a function is a block, and a block is an expression: its
//! value is the last expression, written without `;`.

/// Booking fee in cents: 10 % of the price, but never less than 50 cents.
///
/// No `return`: the `if` is the last expression of the body and both
/// branches produce a `u32`.
///
/// ```
/// use taquilla_basics::functions::booking_fee;
/// assert_eq!(booking_fee(4_500), 450);
/// assert_eq!(booking_fee(300), 50);
/// ```
#[must_use]
pub const fn booking_fee(price_cents: u32) -> u32 {
    let fee = price_cents / 10;
    if fee < 50 { 50 } else { fee }
}

/// Subtotal, fees and total of an order, returned together as a tuple.
///
/// Java needs a class or a record to return three values; a tuple is
/// enough here. The inner block computes `fees` and is itself an expression.
///
/// ```
/// use taquilla_basics::functions::order_total;
/// assert_eq!(order_total(4_500, 2), (9_000, 900, 9_900));
/// ```
#[must_use]
pub fn order_total(price_cents: u32, quantity: u32) -> (u64, u64, u64) {
    let subtotal = u64::from(price_cents) * u64::from(quantity);
    let fees = {
        let per_ticket = u64::from(booking_fee(price_cents));
        per_ticket * u64::from(quantity)
    };
    (subtotal, fees, subtotal + fees)
}

/// Discount in percent for a customer.
///
/// `return` still exists, for leaving early. The rest of the function is
/// the usual expression-based style.
///
/// ```
/// use taquilla_basics::functions::discount_percent;
/// assert_eq!(discount_percent(2, false), 100);
/// assert_eq!(discount_percent(30, true), 15);
/// assert_eq!(discount_percent(30, false), 0);
/// ```
#[must_use]
pub const fn discount_percent(age: u8, is_member: bool) -> u8 {
    if age < 3 {
        return 100;
    }
    let base = if age < 18 || age >= 65 { 30 } else { 0 };
    if is_member { base + 15 } else { base }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fee_threshold_is_five_euros() {
        assert_eq!(booking_fee(499), 50);
        assert_eq!(booking_fee(500), 50);
        assert_eq!(booking_fee(510), 51);
    }

    #[test]
    fn large_orders_do_not_overflow() {
        let (subtotal, _, total) = order_total(u32::MAX, 8);
        assert_eq!(subtotal, u64::from(u32::MAX) * 8);
        assert!(total > subtotal);
    }

    #[test]
    fn senior_member_adds_both_discounts() {
        assert_eq!(discount_percent(70, true), 45);
    }
}
