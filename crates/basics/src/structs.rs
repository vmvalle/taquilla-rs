//! Rust has no classes. Data goes in a `struct`, behaviour in `impl`
//! blocks, and shared contracts in traits (see the `traits` module).
//! There is no inheritance and no `null`.

use std::fmt;

use crate::enums::SaleError;

/// A venue with a fixed number of seats.
///
/// The fields are private (no `pub`), so other modules can only change a
/// venue through its methods, as with `private` fields in Java. `derive`
/// asks the compiler to write `Debug`, `Clone` and `==` for us: the
/// equivalent of an IDE generating `toString`, `clone` and `equals`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Venue {
    name: String,
    capacity: u32,
    sold: u32,
}

impl Venue {
    /// Associated function (no `self`): Rust's version of a constructor.
    /// `new` is only a convention, not a keyword.
    ///
    /// `capacity` alone is shorthand for `capacity: capacity`.
    #[must_use]
    pub fn new(name: &str, capacity: u32) -> Self {
        Self {
            name: name.to_owned(),
            capacity,
            sold: 0,
        }
    }

    /// The venue's name. `&self` borrows the venue to read it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Seats still for sale.
    #[must_use]
    pub const fn available(&self) -> u32 {
        self.capacity - self.sold
    }

    /// Whether every seat has been sold.
    #[must_use]
    pub const fn is_sold_out(&self) -> bool {
        self.available() == 0
    }

    /// Sells `quantity` seats. `&mut self` borrows the venue to change it.
    ///
    /// ```
    /// use taquilla_basics::enums::SaleError;
    /// use taquilla_basics::structs::Venue;
    ///
    /// let mut venue = Venue::new("Sala Galileo", 3);
    /// assert_eq!(venue.sell(2), Ok(1));
    /// assert_eq!(venue.sell(2), Err(SaleError::NotEnoughSeats { requested: 2, available: 1 }));
    /// ```
    ///
    /// # Errors
    ///
    /// [`SaleError::ZeroQuantity`] if `quantity` is 0, and
    /// [`SaleError::NotEnoughSeats`] if fewer seats are left.
    pub const fn sell(&mut self, quantity: u32) -> Result<u32, SaleError> {
        let available = self.available();
        if quantity == 0 {
            return Err(SaleError::ZeroQuantity);
        }
        if quantity > available {
            return Err(SaleError::NotEnoughSeats {
                requested: quantity,
                available,
            });
        }
        self.sold += quantity;
        Ok(self.available())
    }

    /// Consumes this venue (`self` by value) and returns a renamed copy.
    ///
    /// `..self` is the struct update syntax: the fields not written here
    /// are taken from `self`.
    #[must_use]
    pub fn renamed(self, name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..self
        }
    }
}

/// `Display` is what `{}` prints: the `toString()` meant for users.
/// `Debug` (derived above) is what `{:?}` prints, for developers.
impl fmt::Display for Venue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}/{} sold)", self.name, self.sold, self.capacity)
    }
}

/// A seat number. A tuple struct with one field, also called a *newtype*:
/// it costs the same as a `u16`, but the compiler will not let you pass a
/// quantity where a seat number is expected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SeatNumber(pub u16);

/// Tickets sold through each channel.
///
/// `Default` builds a value with every field at its default (0 for
/// numbers), like a no-argument constructor.
///
/// ```
/// use taquilla_basics::structs::SalesByChannel;
/// let mut sales = SalesByChannel::default();
/// sales.online += 3;
/// assert_eq!(sales.total(), 3);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SalesByChannel {
    /// Sold on the website.
    pub online: u32,
    /// Sold at the box office window.
    pub box_office: u32,
}

impl SalesByChannel {
    /// Tickets sold through every channel.
    #[must_use]
    pub const fn total(&self) -> u32 {
        self.online + self.box_office
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_venue_is_empty() {
        let venue = Venue::new("Sala Galileo", 300);
        assert_eq!(venue.name(), "Sala Galileo");
        assert_eq!(venue.available(), 300);
        assert!(!venue.is_sold_out());
    }

    #[test]
    fn selling_everything_sells_out() {
        let mut venue = Venue::new("Sala Galileo", 2);
        assert_eq!(venue.sell(2), Ok(0));
        assert!(venue.is_sold_out());
        assert_eq!(venue.sell(0), Err(SaleError::ZeroQuantity));
    }

    #[test]
    fn renamed_keeps_the_sales() {
        let mut venue = Venue::new("Sala Galileo", 10);
        venue.sell(4).unwrap();
        let venue = venue.renamed("Galileo Galilei");
        assert_eq!(venue.to_string(), "Galileo Galilei (4/10 sold)");
    }

    #[test]
    fn seat_numbers_compare_like_numbers() {
        assert!(SeatNumber(3) < SeatNumber(12));
    }
}
