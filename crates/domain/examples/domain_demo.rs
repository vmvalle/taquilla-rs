//! Builds one show of each kind and prints its capacity.
//!
//! Run with `cargo run -p taquilla-domain --example domain_demo`.

use chrono::{TimeZone, Utc};
use taquilla_domain::show::{Capacity, Seat, Session, Show, ShowKind, Zone};

fn main() {
    let starts_at = Utc
        .with_ymd_and_hms(2027, 3, 14, 21, 0, 0)
        .single()
        .expect("a valid, unambiguous UTC date");

    let shows = [
        (
            Show {
                title: "Noche de jazz".into(),
                kind: ShowKind::Concert,
                city: "Madrid".into(),
                venue: "Sala Clamores".into(),
            },
            Capacity::Zones(vec![
                Zone {
                    name: "floor".into(),
                    capacity: 400,
                    price_cents: 3_500,
                },
                Zone {
                    name: "stand".into(),
                    capacity: 150,
                    price_cents: 5_000,
                },
            ]),
        ),
        (
            Show {
                title: "Estreno: El viaje".into(),
                kind: ShowKind::Cinema,
                city: "Valencia".into(),
                venue: "Cines Lys, sala 3".into(),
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
                title: "Final de copa".into(),
                kind: ShowKind::Sports,
                city: "Sevilla".into(),
                venue: "Estadio La Cartuja".into(),
            },
            Capacity::General { capacity: 57_000 },
        ),
    ];

    for (show, capacity) in shows {
        let session = Session {
            starts_at,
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
