//! Typed identifiers (*newtypes*).
//!
//! A `SessionId` and a `BookingId` are both UUIDs, but mixing them up is a
//! bug. Wrapping each in its own struct makes that bug a compile error, at
//! zero cost: the wrapper has the same size and layout as the `Uuid` inside.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Declares an identifier newtype with its conversions. A `macro_rules!`
/// macro writes the same ~40 lines for each type at compile time.
macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        // `transparent`: in JSON the id is just the UUID string, not an object.
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Wraps an existing UUID. `const` so ids can be constants.
            #[must_use]
            pub const fn from_uuid(uuid: Uuid) -> Self {
                Self(uuid)
            }

            /// The UUID inside.
            #[must_use]
            pub const fn as_uuid(&self) -> &Uuid {
                &self.0
            }
        }

        impl From<Uuid> for $name {
            fn from(uuid: Uuid) -> Self {
                Self(uuid)
            }
        }

        impl From<$name> for Uuid {
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(text).map(Self)
            }
        }
    };
}

id_type!(
    /// Identifies a show (a concert, a match, a film).
    ShowId
);
id_type!(
    /// Identifies a session of a show.
    SessionId
);
id_type!(
    /// Identifies a booking.
    BookingId
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newtypes_cost_nothing() {
        assert_eq!(size_of::<BookingId>(), size_of::<Uuid>());
        assert_eq!(size_of::<Option<SessionId>>(), size_of::<Option<Uuid>>());
    }

    #[test]
    fn parse_and_display_round_trip() {
        let text = "67e55044-10b1-426f-9247-bb680e5fe0c8";
        let id: SessionId = text.parse().unwrap();
        assert_eq!(id.to_string(), text);
        assert!("not-a-uuid".parse::<SessionId>().is_err());
    }

    #[test]
    fn conversions_with_from() {
        let uuid = Uuid::from_u128(7);
        let id = BookingId::from(uuid);
        assert_eq!(Uuid::from(id), uuid);
        assert_eq!(id.as_uuid(), &uuid);
    }
}
