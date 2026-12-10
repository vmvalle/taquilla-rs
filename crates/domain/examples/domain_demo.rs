//! Builds one show of each kind and prints its capacity.
//!
//! Run with `cargo run -p taquilla-domain --example domain_demo`.

use chrono::{TimeZone, Utc};
use taquilla_domain::show::{Capacity, Seat, Session, Show, ShowKind, Zone};
use taquilla_domain::{Money, SessionId, ShowId};
use uuid::Uuid;

fn main() {
    let starts_at = Utc
        .with_ymd_and_hms(2027, 3, 14, 21, 0, 0)
        .single()
        .expect("a valid, unambiguous UTC date");

    let shows = [
        (
            Show {
                id: ShowId::from(Uuid::from_u128(1)),
                title: "Noche de jazz".into(),
                kind: ShowKind::Concert,
                city: "Madrid".into(),
                venue: "Sala Clamores".into(),
                description: None,
                sessions: Vec::new(),
            },
            Capacity::Zones(vec![
                Zone {
                    name: "floor".into(),
                    capacity: 400,
                    price: Money::from_cents(3_500),
                },
                Zone {
                    name: "stand".into(),
                    capacity: 150,
                    price: Money::from_cents(5_000),
                },
            ]),
        ),
        (
            Show {
                id: ShowId::from(Uuid::from_u128(2)),
                title: "Estreno: El viaje".into(),
                kind: ShowKind::Cinema,
                city: "Valencia".into(),
                venue: "Cines Lys, sala 3".into(),
                description: None,
                sessions: Vec::new(),
            },
            // 8 rows of 14 seats, built with nested iterators.
            Capacity::Seats(
                (1..=8u8)
                    .flat_map(|row| (1..=14u8).map(move |number| Seat { row, number }))
                    .collect(),
            ),
        ),
        (
            Show {
                id: ShowId::from(Uuid::from_u128(3)),
                title: "Final de copa".into(),
                kind: ShowKind::Sports,
                city: "Sevilla".into(),
                venue: "Estadio La Cartuja".into(),
                description: None,
                sessions: Vec::new(),
            },
            Capacity::General { capacity: 57_000 },
        ),
    ];

    for (number, (show, capacity)) in (1..).zip(shows) {
        let session = Session {
            id: SessionId::from(Uuid::from_u128(number)),
            starts_at,
            price: Money::from_cents(3_000),
            capacity,
        };
        let layout = match &session.capacity {
            Capacity::General { .. } => "general admission",
            Capacity::Zones(zones) => &format!("{} zones", zones.len()),
            Capacity::Seats(_) => "numbered seats",
        };
        println!(
            "{:<18} {:?} in {} ({}): {} places, {layout}",
            show.title,
            show.kind,
            show.city,
            show.venue,
            session.capacity.total()
        );
    }
}
