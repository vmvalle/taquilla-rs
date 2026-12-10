//! How a booking takes places from a session.

use std::fmt;
use std::str::FromStr;

/// The concurrency strategy used to take places. Chosen by configuration
/// (`BOOKING_STRATEGY`), so the three can be compared under the same load.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Strategy {
    /// A. One conditional `update` checks and takes in a single statement.
    /// The default.
    #[default]
    Atomic,
    /// B. `select ... for update` locks the row, Rust decides, then `update`.
    Pessimistic,
    /// C. Read without locking, then `update ... where version = $n`; retry
    /// if another transaction changed the row in between.
    Optimistic {
        /// Attempts after the first one before giving up.
        max_retries: u32,
    },
}

impl Strategy {
    /// The three strategies, with a default retry limit for C.
    pub const ALL: [Self; 3] = [
        Self::Atomic,
        Self::Pessimistic,
        Self::Optimistic { max_retries: 50 },
    ];
}

impl fmt::Display for Strategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Atomic => "atomic",
            Self::Pessimistic => "pessimistic",
            Self::Optimistic { .. } => "optimistic",
        })
    }
}

/// A strategy name that is not `atomic`, `pessimistic` or `optimistic`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownStrategy(pub String);

impl fmt::Display for UnknownStrategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown booking strategy {:?} (expected atomic, pessimistic or optimistic)",
            self.0
        )
    }
}

impl std::error::Error for UnknownStrategy {}

impl FromStr for Strategy {
    type Err = UnknownStrategy;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|strategy| strategy.to_string().eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| UnknownStrategy(name.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_name() {
        for strategy in Strategy::ALL {
            assert_eq!(strategy.to_string().parse(), Ok(strategy));
        }
        assert_eq!(" ATOMIC ".parse(), Ok(Strategy::Atomic));
        assert!("magic".parse::<Strategy>().is_err());
    }
}
