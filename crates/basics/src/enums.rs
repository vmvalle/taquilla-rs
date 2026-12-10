//! Enums whose variants carry data, `match`, and the two enums of the
//! standard library that replace `null` and exceptions: `Option` and
//! `Result`.

use std::fmt;

/// Kinds of ticket. Unlike a Java `enum`, each variant can hold its own
/// data, and different variants can hold different data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketKind {
    /// Full price.
    General,
    /// Reduced price, depending on the customer's age.
    Reduced {
        /// Age of the customer.
        age: u8,
    },
    /// Premium seat, with or without access to the lounge.
    Vip {
        /// Whether the ticket includes the lounge.
        lounge: bool,
    },
}

impl TicketKind {
    /// Price of this kind of ticket, from the base price in cents.
    ///
    /// `match` takes the variant apart and binds its fields. An arm can add
    /// a condition with `if` (a *guard*). If a variant is left out, the code
    /// does not compile.
    ///
    /// ```
    /// use taquilla_basics::enums::TicketKind;
    /// assert_eq!(TicketKind::General.price(2_000), 2_000);
    /// assert_eq!(TicketKind::Reduced { age: 8 }.price(2_000), 1_000);
    /// assert_eq!(TicketKind::Reduced { age: 70 }.price(2_000), 1_600);
    /// assert_eq!(TicketKind::Vip { lounge: true }.price(2_000), 6_000);
    /// ```
    #[must_use]
    pub const fn price(self, base_cents: u32) -> u32 {
        match self {
            Self::General => base_cents,
            Self::Reduced { age } if age < 12 => base_cents / 2,
            Self::Reduced { .. } => base_cents / 10 * 8,
            Self::Vip { lounge: true } => base_cents * 3,
            Self::Vip { lounge: false } => base_cents * 2,
        }
    }
}

/// Why a sale failed. Returned inside a `Result` instead of thrown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaleError {
    /// Asked for zero tickets.
    ZeroQuantity,
    /// Asked for more tickets than are left.
    NotEnoughSeats {
        /// Tickets asked for.
        requested: u32,
        /// Tickets left.
        available: u32,
    },
}

impl fmt::Display for SaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroQuantity => f.write_str("at least one ticket is required"),
            Self::NotEnoughSeats {
                requested,
                available,
            } => write!(f, "asked for {requested} tickets, only {available} left"),
        }
    }
}

/// The cheapest price, or `None` if there are no prices.
///
/// `Option<T>` is either `Some(value)` or `None`. The caller cannot use the
/// value without checking which one it got: there is no `null` to forget.
///
/// ```
/// use taquilla_basics::enums::cheapest;
/// assert_eq!(cheapest(&[4_500, 2_000, 3_000]), Some(2_000));
/// assert_eq!(cheapest(&[]), None);
/// ```
#[must_use]
pub fn cheapest(prices: &[u32]) -> Option<u32> {
    let mut best = None;
    for &price in prices {
        best = match best {
            Some(current) if current <= price => Some(current),
            _ => Some(price),
        };
    }
    best
}

/// A sentence about the cheapest price, with `let ... else`: bind the
/// value or leave the function.
///
/// ```
/// use taquilla_basics::enums::cheapest_message;
/// assert_eq!(cheapest_message(&[2_550]), "from 25.50 EUR");
/// assert_eq!(cheapest_message(&[]), "no prices yet");
/// ```
#[must_use]
pub fn cheapest_message(prices: &[u32]) -> String {
    let Some(cents) = cheapest(prices) else {
        return "no prices yet".to_owned();
    };
    format!("from {}.{:02} EUR", cents / 100, cents % 100)
}

/// Parses a ticket kind typed at the box office: `"general"`, `"vip"`,
/// `"vip+lounge"` or `"reduced:AGE"`.
///
/// Errors are values: `Result<T, E>` is either `Ok(value)` or `Err(error)`.
/// The `?` after `parse()` returns the error early, as chapter 04 explains.
///
/// ```
/// use taquilla_basics::enums::{TicketKind, parse_kind};
/// assert_eq!(parse_kind("vip+lounge"), Ok(TicketKind::Vip { lounge: true }));
/// assert_eq!(parse_kind("reduced:9"), Ok(TicketKind::Reduced { age: 9 }));
/// assert!(parse_kind("reduced:old").is_err());
/// assert!(parse_kind("backstage").is_err());
/// ```
///
/// # Errors
///
/// A message describing the text that could not be understood.
pub fn parse_kind(input: &str) -> Result<TicketKind, String> {
    let kind = match input.trim() {
        "general" => TicketKind::General,
        "vip" => TicketKind::Vip { lounge: false },
        "vip+lounge" => TicketKind::Vip { lounge: true },
        other => {
            let Some(age) = other.strip_prefix("reduced:") else {
                return Err(format!("unknown ticket kind: {other}"));
            };
            let age: u8 = age.parse().map_err(|_| format!("invalid age: {age}"))?;
            TicketKind::Reduced { age }
        }
    };
    Ok(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twelve_year_olds_pay_the_reduced_rate() {
        assert_eq!(TicketKind::Reduced { age: 12 }.price(1_000), 800);
    }

    #[test]
    fn errors_read_well() {
        let error = SaleError::NotEnoughSeats {
            requested: 4,
            available: 1,
        };
        assert_eq!(error.to_string(), "asked for 4 tickets, only 1 left");
    }

    #[test]
    fn if_let_reads_a_single_variant() {
        let mut lounges = 0;
        for kind in [
            TicketKind::General,
            TicketKind::Vip { lounge: true },
            TicketKind::Vip { lounge: false },
        ] {
            if let TicketKind::Vip { lounge: true } = kind {
                lounges += 1;
            }
        }
        assert_eq!(lounges, 1);
    }
}
