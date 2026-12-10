//! Shows, sessions and capacity: what Taquilla sells.

use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::{SessionId, ShowId};
use crate::money::Money;

/// Kind of show. A plain enum without data: `Copy`, comparable and usable as
/// a map key. In JSON: `"concert"`, `"sports"`, `"cinema"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShowKind {
    /// Music: priced dynamically by occupancy.
    Concert,
    /// Sports event: discounts for season passes.
    Sports,
    /// Film: fixed price.
    Cinema,
}

impl ShowKind {
    /// Every kind, in a fixed order.
    pub const ALL: [Self; 3] = [Self::Concert, Self::Sports, Self::Cinema];

    /// The name used in JSON and in search queries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Concert => "concert",
            Self::Sports => "sports",
            Self::Cinema => "cinema",
        }
    }
}

/// A kind name that is not `concert`, `sports` or `cinema`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("unknown show kind {0:?} (expected concert, sports or cinema)")]
pub struct UnknownKind(pub String);

impl FromStr for ShowKind {
    type Err = UnknownKind;

    /// Case-insensitive: `"Concert"` and `"CONCERT"` are accepted.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str().eq_ignore_ascii_case(name))
            .ok_or_else(|| UnknownKind(name.to_owned()))
    }
}

/// A zone of a venue with its own capacity and base price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zone {
    /// Zone name (`floor`, `stand`...).
    pub name: String,
    /// Places in the zone.
    pub capacity: u32,
    /// Base price of one ticket.
    pub price: Money,
}

/// A numbered seat. Two bytes, so it is cheap to copy.
///
/// In JSON a seat is the pair `[row, number]`: a cinema room has hundreds of
/// seats, and `{"row": 1, "number": 1}` would triple the size of the file.
/// `from`/`into` tell serde to go through the tuple.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "(u8, u8)", into = "(u8, u8)")]
pub struct Seat {
    /// Row number, from 1.
    pub row: u8,
    /// Seat number within the row, from 1.
    pub number: u8,
}

impl From<(u8, u8)> for Seat {
    fn from((row, number): (u8, u8)) -> Self {
        Self { row, number }
    }
}

impl From<Seat> for (u8, u8) {
    fn from(seat: Seat) -> Self {
        (seat.row, seat.number)
    }
}

/// How the capacity of a session is organized.
///
/// Each variant carries different data. In Java this would be a `sealed
/// interface` with three `record`s; here it is a single type that occupies
/// the size of its largest variant plus a small tag.
///
/// In JSON the variant goes in `"type"` and its data in `"layout"` (*adjacent
/// tagging*): `{"type": "general", "layout": {"capacity": 500}}`. The
/// internally tagged form (`{"type": "zones", ...fields}`) cannot hold
/// `Zones(Vec<Zone>)`, because a list has no fields to put the tag next to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "layout", rename_all = "snake_case")]
pub enum Capacity {
    /// Unnumbered standing room (e.g. a stadium stand sold as a whole).
    General {
        /// Number of places.
        capacity: u32,
    },
    /// Zones with their own capacity (floor, stands...).
    Zones(Vec<Zone>),
    /// Numbered seats (cinema).
    Seats(Vec<Seat>),
}

impl Capacity {
    /// Total number of places, whatever the layout.
    ///
    /// The `match` is exhaustive: adding a variant to [`Capacity`] makes this
    /// function fail to compile until the new case is handled.
    ///
    /// ```
    /// use taquilla_domain::show::{Capacity, Seat};
    ///
    /// assert_eq!(Capacity::General { capacity: 500 }.total(), 500);
    /// let seats = Capacity::Seats(vec![Seat { row: 1, number: 1 }, Seat { row: 1, number: 2 }]);
    /// assert_eq!(seats.total(), 2);
    /// ```
    #[must_use]
    pub fn total(&self) -> u32 {
        match self {
            Capacity::General { capacity } => *capacity,
            Capacity::Zones(zones) => zones.iter().map(|z| z.capacity).sum(),
            // A venue cannot have more than u32::MAX seats; saturate instead
            // of truncating silently if it ever did.
            Capacity::Seats(seats) => u32::try_from(seats.len()).unwrap_or(u32::MAX),
        }
    }

    /// The zone with the given name, if this capacity is organized in zones.
    ///
    /// `Option<&Zone>` makes absence explicit in the type: there is no `null`.
    #[must_use]
    pub fn zone(&self, name: &str) -> Option<&Zone> {
        let Capacity::Zones(zones) = self else {
            return None;
        };
        zones.iter().find(|z| z.name == name)
    }
}

/// Something you can buy tickets for: a concert, a match or a film.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Show {
    /// Identifier of the show.
    pub id: ShowId,
    /// Name shown to the public.
    pub title: String,
    /// Concert, sports or cinema.
    pub kind: ShowKind,
    /// City where it takes place.
    pub city: String,
    /// Venue name.
    pub venue: String,
    /// Optional, and absent in older files: `default` fills in `None` when
    /// the field is missing, and `skip_serializing_if` leaves it out when
    /// writing, so old and new readers keep working.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Performances of the show; may be empty in older files.
    #[serde(default)]
    pub sessions: Vec<Session>,
}

/// A concrete performance of a show, with date and capacity.
///
/// `starts_at` travels as an RFC 3339 string (`"2027-03-14T21:00:00Z"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// Identifier of the session.
    pub id: SessionId,
    /// Start time, in UTC.
    pub starts_at: DateTime<Utc>,
    /// Base price of one ticket, before the pricing policy of chapter 05.
    /// Zones also carry their own prices; for a zoned session this is the
    /// cheapest one (the "from" price on the poster).
    pub price: Money,
    /// How many places there are and how they are organized.
    pub capacity: Capacity,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(name: &str, capacity: u32) -> Zone {
        Zone {
            name: name.to_owned(),
            capacity,
            price: Money::from_cents(1_000),
        }
    }

    #[test]
    fn total_of_general_capacity() {
        assert_eq!(Capacity::General { capacity: 300 }.total(), 300);
    }

    #[test]
    fn total_of_zones_adds_them_up() {
        let capacity = Capacity::Zones(vec![zone("floor", 800), zone("stand", 1_200)]);
        assert_eq!(capacity.total(), 2_000);
    }

    #[test]
    fn total_of_seats_counts_them() {
        let seats = (1..=10)
            .flat_map(|row| (1..=12).map(move |number| Seat { row, number }))
            .collect();
        assert_eq!(Capacity::Seats(seats).total(), 120);
    }

    #[test]
    fn zone_lookup() {
        let capacity = Capacity::Zones(vec![zone("floor", 800)]);
        assert_eq!(capacity.zone("floor").map(|z| z.capacity), Some(800));
        assert_eq!(capacity.zone("vip"), None);
        assert_eq!(Capacity::General { capacity: 1 }.zone("floor"), None);
    }

    #[test]
    fn seat_is_two_bytes() {
        assert_eq!(std::mem::size_of::<Seat>(), 2);
    }

    #[test]
    fn json_shapes() -> serde_json::Result<()> {
        assert_eq!(serde_json::to_string(&ShowKind::Cinema)?, r#""cinema""#);
        assert_eq!(
            serde_json::to_string(&Capacity::General { capacity: 500 })?,
            r#"{"type":"general","layout":{"capacity":500}}"#
        );
        assert_eq!(
            serde_json::to_string(&Capacity::Seats(vec![Seat { row: 1, number: 2 }]))?,
            r#"{"type":"seats","layout":[[1,2]]}"#
        );
        assert_eq!(
            serde_json::to_string(&Capacity::Zones(vec![zone("floor", 800)]))?,
            r#"{"type":"zones","layout":[{"name":"floor","capacity":800,"price":1000}]}"#
        );
        Ok(())
    }

    #[test]
    fn show_round_trip_and_optional_fields() -> serde_json::Result<()> {
        // An "old" document: no description, no sessions.
        let old = r#"{
            "id": "6f1c2a4e-0000-4000-8000-000000000001",
            "title": "Noche de jazz",
            "kind": "concert",
            "city": "Madrid",
            "venue": "Sala Clamores"
        }"#;
        let show: Show = serde_json::from_str(old)?;
        assert_eq!(show.description, None);
        assert_eq!(show.sessions, []);

        let json = serde_json::to_string(&show)?;
        assert!(!json.contains("description"), "None is not written");
        assert_eq!(serde_json::from_str::<Show>(&json)?, show);
        Ok(())
    }

    #[test]
    fn kinds_parse_from_their_names() {
        for kind in ShowKind::ALL {
            assert_eq!(kind.as_str().to_uppercase().parse(), Ok(kind));
            // The JSON name and the query name are the same.
            assert_eq!(
                serde_json::to_string(&kind).unwrap(),
                format!("\"{}\"", kind.as_str())
            );
        }
        assert_eq!(
            "opera".parse::<ShowKind>(),
            Err(UnknownKind("opera".to_owned()))
        );
    }

    #[test]
    fn unknown_kind_is_rejected() {
        let error = serde_json::from_str::<ShowKind>(r#""opera""#).unwrap_err();
        assert!(error.to_string().contains("unknown variant `opera`"));
    }
}
