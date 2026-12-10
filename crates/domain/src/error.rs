//! Domain errors and validations.
//!
//! The domain is a library, so its errors are typed enums (`thiserror`):
//! callers can `match` on the cause and translate it to an HTTP status
//! (module 10) or a gRPC `Status` (module 13). Binaries use `anyhow`.

use std::num::ParseIntError;
use std::str::FromStr;

use thiserror::Error;

use crate::booking::InvalidTransition;
use crate::ids::{BookingId, SessionId};
use crate::show::ShowKind;

/// Maximum number of tickets in a single booking.
pub const MAX_TICKETS_PER_BOOKING: u32 = 8;

/// Everything that can go wrong when booking tickets.
///
/// Each variant is one business cause. The messages are written for the
/// person reading a log or an API response, without looking at the code.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum BookingError {
    /// No session has that id.
    #[error("session {0} does not exist")]
    SessionNotFound(SessionId),

    /// No booking has that id.
    #[error("booking {0} does not exist")]
    BookingNotFound(BookingId),

    /// Fewer places left than requested.
    #[error("not enough capacity: requested {requested}, available {available}")]
    InsufficientCapacity {
        /// Places asked for.
        requested: u32,
        /// Places left.
        available: u32,
    },

    /// Zero tickets, or more than the maximum per booking.
    #[error("the quantity must be between 1 and {max}")]
    InvalidQuantity {
        /// Largest quantity allowed.
        max: u32,
    },

    /// `#[from]` generates `impl From<InvalidTransition> for BookingError`,
    /// so `?` converts it automatically. `#[error(transparent)]` reuses the
    /// inner message.
    #[error(transparent)]
    InvalidTransition(#[from] InvalidTransition),

    /// No pricing policy is registered for this kind of show.
    #[error("no pricing policy for {0:?} shows")]
    NoPricingPolicy(ShowKind),

    /// An amount does not fit in [`Money`](crate::Money).
    #[error("the amount is too large")]
    AmountOverflow,

    /// The booking store failed. The text is a short summary that is safe
    /// to show; the details stay in the log of the service that failed. A
    /// `String` and not the driver's error type keeps the domain free of
    /// database dependencies.
    #[error("the booking store failed: {0}")]
    Storage(String),
}

/// Checks that a requested quantity is within the allowed range.
///
/// # Errors
/// [`BookingError::InvalidQuantity`] if it is 0 or above
/// [`MAX_TICKETS_PER_BOOKING`].
pub const fn validate_quantity(quantity: u32) -> Result<u32, BookingError> {
    if quantity == 0 || quantity > MAX_TICKETS_PER_BOOKING {
        return Err(BookingError::InvalidQuantity {
            max: MAX_TICKETS_PER_BOOKING,
        });
    }
    Ok(quantity)
}

/// Reserves `requested` places out of `available` and returns what remains.
///
/// ```
/// use taquilla_domain::{BookingError, reserve};
///
/// assert_eq!(reserve(10, 3), Ok(7));
/// assert_eq!(
///     reserve(2, 5),
///     Err(BookingError::InsufficientCapacity { requested: 5, available: 2 })
/// );
/// ```
///
/// # Errors
/// [`BookingError::InvalidQuantity`] or [`BookingError::InsufficientCapacity`].
pub fn reserve(available: u32, requested: u32) -> Result<u32, BookingError> {
    let requested = validate_quantity(requested)?; // `?` returns early on Err
    available
        .checked_sub(requested)
        .ok_or(BookingError::InsufficientCapacity {
            requested,
            available,
        })
}

/// One line of a booking request as typed by a user: `"floor:2"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineRequest {
    /// Zone name, trimmed.
    pub zone: String,
    /// Number of tickets, already validated.
    pub quantity: u32,
}

/// Why a `"zone:quantity"` text could not be parsed.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ParseLineError {
    /// The text has no `:` between zone and quantity.
    #[error("expected `zone:quantity`, got {0:?}")]
    MissingSeparator(String),

    /// Nothing before the `:`.
    #[error("the zone name is empty")]
    EmptyZone,

    /// Keeps the original error as `source()`: the chain is not lost, like
    /// `getCause()` in Java.
    #[error("the quantity is not a number")]
    NotANumber(#[from] ParseIntError),

    /// The text is well formed but the quantity is not allowed.
    #[error(transparent)]
    OutOfRange(#[from] BookingError),
}

impl FromStr for LineRequest {
    type Err = ParseLineError;

    /// Enables `"floor:2".parse::<LineRequest>()`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (zone, quantity) = text
            .split_once(':')
            .ok_or_else(|| ParseLineError::MissingSeparator(text.to_owned()))?;
        let zone = zone.trim();
        if zone.is_empty() {
            return Err(ParseLineError::EmptyZone);
        }
        // Two conversions through `?`: ParseIntError → NotANumber and
        // BookingError → OutOfRange, both thanks to `#[from]`.
        let quantity = validate_quantity(quantity.trim().parse()?)?;
        Ok(Self {
            zone: zone.to_owned(),
            quantity,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::*;

    #[test]
    fn quantity_bounds() {
        assert_eq!(validate_quantity(1), Ok(1));
        assert_eq!(validate_quantity(MAX_TICKETS_PER_BOOKING), Ok(8));
        assert_eq!(
            validate_quantity(0),
            Err(BookingError::InvalidQuantity { max: 8 })
        );
        assert_eq!(
            validate_quantity(9),
            Err(BookingError::InvalidQuantity { max: 8 })
        );
    }

    #[test]
    fn reserve_takes_from_the_available_places() {
        assert_eq!(reserve(10, 3), Ok(7));
        assert_eq!(reserve(3, 3), Ok(0));
    }

    #[test]
    fn reserve_rejects_more_than_available() {
        assert!(matches!(
            reserve(2, 5),
            Err(BookingError::InsufficientCapacity {
                requested: 5,
                available: 2
            })
        ));
    }

    #[test]
    fn reserve_validates_before_checking_capacity() {
        assert_eq!(
            reserve(100, 0),
            Err(BookingError::InvalidQuantity { max: 8 })
        );
    }

    #[test]
    fn invalid_transition_converts_with_question_mark() {
        fn pay_expired() -> Result<(), BookingError> {
            Err(InvalidTransition {
                from: "Expired",
                to: "Paid",
            })?;
            Ok(())
        }
        assert_eq!(
            pay_expired(),
            Err(BookingError::InvalidTransition(InvalidTransition {
                from: "Expired",
                to: "Paid"
            }))
        );
    }

    #[test]
    fn messages_are_readable() {
        let session = SessionId::from(uuid::Uuid::from_u128(7));
        assert_eq!(
            BookingError::SessionNotFound(session).to_string(),
            "session 00000000-0000-0000-0000-000000000007 does not exist"
        );
        assert_eq!(
            BookingError::InsufficientCapacity {
                requested: 4,
                available: 1
            }
            .to_string(),
            "not enough capacity: requested 4, available 1"
        );
        assert_eq!(
            BookingError::from(InvalidTransition {
                from: "Issued",
                to: "Paid"
            })
            .to_string(),
            "invalid transition from Issued to Paid"
        );
    }

    #[test]
    fn parses_a_valid_line() {
        assert_eq!(
            " floor : 2 ".parse::<LineRequest>(),
            Ok(LineRequest {
                zone: "floor".into(),
                quantity: 2
            })
        );
    }

    #[test]
    fn parse_errors_one_per_variant() {
        assert_eq!(
            "floor".parse::<LineRequest>(),
            Err(ParseLineError::MissingSeparator("floor".into()))
        );
        assert_eq!(":2".parse::<LineRequest>(), Err(ParseLineError::EmptyZone));
        assert!(matches!(
            "floor:two".parse::<LineRequest>(),
            Err(ParseLineError::NotANumber(_))
        ));
        assert_eq!(
            "floor:12".parse::<LineRequest>(),
            Err(ParseLineError::OutOfRange(BookingError::InvalidQuantity {
                max: 8
            }))
        );
    }

    #[test]
    fn the_cause_is_kept_as_source() {
        let err = "floor:x".parse::<LineRequest>().unwrap_err();
        let source = err.source().expect("NotANumber keeps the ParseIntError");
        assert_eq!(source.to_string(), "invalid digit found in string");
    }
}
