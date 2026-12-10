//! Shows, sessions and capacity: what Taquilla sells.

use chrono::{DateTime, Utc};

/// Kind of show. A plain enum without data: `Copy`, comparable and usable as
/// a map key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShowKind {
    Concert,
    Sports,
    Cinema,
}

/// A zone of a venue with its own capacity and base price.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    pub name: String,
    pub capacity: u32,
    pub price_cents: u64,
}

/// A numbered seat. Two bytes, so it is cheap to copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Seat {
    pub row: u8,
    pub number: u8,
}

/// How the capacity of a session is organized.
///
/// Each variant carries different data. In Java this would be a `sealed
/// interface` with three `record`s; here it is a single type that occupies
/// the size of its largest variant plus a small tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capacity {
    /// Unnumbered standing room (e.g. a stadium stand sold as a whole).
    General { capacity: u32 },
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    pub title: String,
    pub kind: ShowKind,
    pub city: String,
    pub venue: String,
}

/// A concrete performance of a show, with date and capacity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub starts_at: DateTime<Utc>,
    pub capacity: Capacity,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(name: &str, capacity: u32) -> Zone {
        Zone {
            name: name.to_owned(),
            capacity,
            price_cents: 1_000,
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
}
