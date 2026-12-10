//! Traits: Rust's closest thing to Java interfaces. Chapter 05 goes deeper;
//! here, just enough to read `impl Display for Venue` without surprises.

use crate::enums::TicketKind;
use crate::functions::booking_fee;

/// Anything with a price in cents.
///
/// Like a Java interface, a trait declares methods and may give default
/// implementations. Unlike one, it can be implemented for types you did not
/// write, in a separate `impl` block.
pub trait Priced {
    /// Price in cents, before fees.
    fn price_cents(&self) -> u32;

    /// Price plus the booking fee. A default method: types get it for free.
    fn price_with_fee(&self) -> u32 {
        let price = self.price_cents();
        price + booking_fee(price)
    }
}

/// A ticket of some kind for a show with a base price.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket {
    /// Base price of the session, in cents.
    pub base_cents: u32,
    /// Kind of ticket.
    pub kind: TicketKind,
}

impl Priced for Ticket {
    fn price_cents(&self) -> u32 {
        self.kind.price(self.base_cents)
    }
}

/// Merchandise sold at the box office, such as a programme or a T-shirt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merchandise {
    /// What it is.
    pub name: String,
    /// Price in cents.
    pub cents: u32,
}

impl Priced for Merchandise {
    fn price_cents(&self) -> u32 {
        self.cents
    }

    // No booking fee on merchandise: this type overrides the default.
    fn price_with_fee(&self) -> u32 {
        self.cents
    }
}

/// Total of a basket that mixes tickets and merchandise.
///
/// `&dyn Priced` is a reference to *some* type that implements `Priced`,
/// chosen at run time, like a `List<Priced>` in Java.
///
/// ```
/// use taquilla_basics::enums::TicketKind;
/// use taquilla_basics::traits::{Merchandise, Priced, Ticket, basket_total};
///
/// let ticket = Ticket { base_cents: 2_000, kind: TicketKind::General };
/// let programme = Merchandise { name: "Programme".to_owned(), cents: 500 };
/// let basket: [&dyn Priced; 2] = [&ticket, &programme];
/// assert_eq!(basket_total(&basket), 2_000 + 200 + 500);
/// ```
#[must_use]
pub fn basket_total(items: &[&dyn Priced]) -> u64 {
    let mut total = 0;
    for item in items {
        total += u64::from(item.price_with_fee());
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tickets_pay_fees_and_merchandise_does_not() {
        let ticket = Ticket {
            base_cents: 300,
            kind: TicketKind::General,
        };
        let shirt = Merchandise {
            name: "T-shirt".to_owned(),
            cents: 1_500,
        };
        assert_eq!(ticket.price_with_fee(), 350);
        assert_eq!(shirt.price_with_fee(), 1_500);
        assert_eq!(shirt.name, "T-shirt");
    }
}
