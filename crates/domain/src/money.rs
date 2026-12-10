//! Money as an integer number of cents. Never `f32`/`f64`: binary floating
//! point cannot represent 0.10 exactly, and rounding errors add up.

use std::fmt;
use std::iter::Sum;
use std::ops::Add;

use serde::{Deserialize, Serialize};

/// An amount in euro cents. Single currency, for simplicity.
///
/// The field is private: the only ways to build a `Money` are the
/// constructors below, and the only arithmetic is the one implemented here.
///
/// In JSON it is a plain integer of cents (`4500`), thanks to
/// `#[serde(transparent)]`: never a decimal number that a client could
/// round wrongly.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Money {
    cents: i64,
}

impl Money {
    /// Zero euros.
    pub const ZERO: Self = Self::from_cents(0);

    /// Builds an amount from cents.
    #[must_use]
    pub const fn from_cents(cents: i64) -> Self {
        Self { cents }
    }

    /// The amount in cents.
    #[must_use]
    pub const fn cents(self) -> i64 {
        self.cents
    }

    /// `self × n`, or `None` if the result does not fit in an `i64`.
    ///
    /// ```
    /// use taquilla_domain::money::Money;
    /// assert_eq!(Money::from_cents(4_500).checked_mul(3), Some(Money::from_cents(13_500)));
    /// assert_eq!(Money::from_cents(i64::MAX).checked_mul(2), None);
    /// ```
    #[must_use]
    pub fn checked_mul(self, n: u32) -> Option<Self> {
        self.cents.checked_mul(i64::from(n)).map(Self::from_cents)
    }

    /// `self + other`, or `None` on overflow.
    #[must_use]
    pub const fn checked_add(self, other: Self) -> Option<Self> {
        match self.cents.checked_add(other.cents) {
            Some(cents) => Some(Self::from_cents(cents)),
            None => None,
        }
    }

    /// Applies a percentage expressed in basis points (10 000 = 100 %),
    /// rounding half away from zero, with a 128-bit intermediate so the
    /// multiplication cannot overflow.
    ///
    /// ```
    /// use taquilla_domain::money::Money;
    /// // 15 % of 10,00 € = 1,50 €
    /// assert_eq!(Money::from_cents(1_000).percent_bp(1_500), Money::from_cents(150));
    /// ```
    #[must_use]
    pub fn percent_bp(self, basis_points: u32) -> Self {
        let scaled = i128::from(self.cents) * i128::from(basis_points);
        let rounded = (scaled + scaled.signum() * 5_000) / 10_000;
        // |result| <= |cents| * u32::MAX / 10_000, which can exceed i64 only
        // for absurd percentages; saturate instead of wrapping.
        Self::from_cents(i64::try_from(rounded).unwrap_or(if rounded < 0 {
            i64::MIN
        } else {
            i64::MAX
        }))
    }
}

/// `+` between two amounts. Overflowing an `i64` of cents (92 billion
/// billion euros) means a bug, so it panics in every build profile instead
/// of wrapping around silently. Use [`Money::checked_add`] with untrusted
/// input.
impl Add for Money {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        self.checked_add(other)
            .expect("Money overflow: amounts are far beyond any real price")
    }
}

/// Enables `iter.sum::<Money>()`.
impl Sum for Money {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::ZERO, Add::add)
    }
}

/// `45.00 EUR`. Formatting is done with integers: no floating point.
impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.cents < 0 { "-" } else { "" };
        let abs = self.cents.unsigned_abs();
        write!(f, "{sign}{}.{:02} EUR", abs / 100, abs % 100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_uses_two_decimals() {
        assert_eq!(Money::from_cents(4_505).to_string(), "45.05 EUR");
        assert_eq!(Money::from_cents(-7).to_string(), "-0.07 EUR");
        assert_eq!(Money::ZERO.to_string(), "0.00 EUR");
    }

    #[test]
    fn sum_of_amounts() {
        let total: Money = [100, 250, 50].into_iter().map(Money::from_cents).sum();
        assert_eq!(total, Money::from_cents(400));
    }

    #[test]
    fn percent_rounds_half_away_from_zero() {
        assert_eq!(Money::from_cents(5).percent_bp(5_000), Money::from_cents(3)); // 2.5 → 3
        assert_eq!(
            Money::from_cents(-5).percent_bp(5_000),
            Money::from_cents(-3)
        );
        assert_eq!(
            Money::from_cents(1_999).percent_bp(10_000),
            Money::from_cents(1_999)
        );
    }

    #[test]
    fn checked_operations_detect_overflow() {
        assert_eq!(
            Money::from_cents(i64::MAX).checked_add(Money::from_cents(1)),
            None
        );
        assert_eq!(Money::from_cents(i64::MAX / 2 + 1).checked_mul(2), None);
    }

    #[test]
    #[should_panic(expected = "Money overflow")]
    fn plain_add_panics_on_overflow() {
        let _ = Money::from_cents(i64::MAX) + Money::from_cents(1);
    }
}
