//! Integration test: a complete booking, using only the public API.
//!
//! Files in `tests/` are compiled as a separate crate that depends on
//! `taquilla_domain` like any other user would. They cannot see private
//! items, so they check that the public API is enough to do the job.

use chrono::{DateTime, Duration, TimeZone, Utc};
use taquilla_domain::booking::{Booking, BookingLine, BookingStatus, total};
use taquilla_domain::catalog::{Catalog, Filter};
use taquilla_domain::pricing::{FULL_BP, PriceRequest, calculate_total, default_policies};
use taquilla_domain::show::{Capacity, ShowKind};
use taquilla_domain::{BookingError, BookingId, LineRequest, Money, ShowRepository, reserve};
use uuid::Uuid;

const SEED: &str = include_str!("../../../data/seed.json");

/// A fixed "now": tests never read the real clock.
fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 3, 1, 12, 0, 0).unwrap()
}

#[test]
fn book_pay_and_issue_concert_tickets() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Find the session in the catalog.
    let catalog = Catalog::from_json(SEED)?;
    let filter = Filter {
        kind: Some(ShowKind::Concert),
        text: Some("rock".into()),
        ..Filter::default()
    };
    let show = catalog
        .search(&filter)
        .next()
        .ok_or("the seed has a rock concert")?;
    assert!(catalog.find(&show.id).is_some());
    let session = &show.sessions[0];

    // 2. Parse what the customer asked for and check the zone exists.
    let request: LineRequest = "floor:2".parse()?;
    let zone = session.capacity.zone(&request.zone).ok_or("zone floor")?;

    // 3. Price it: a concert at 60 % occupancy with the default policies.
    let price_request = PriceRequest {
        base: zone.price,
        occupancy_bp: FULL_BP * 6 / 10,
        sessions: 1,
    };
    let amount = calculate_total(
        &default_policies(),
        show.kind,
        &price_request,
        request.quantity,
    )?;
    // 45,00 € base + 60 % of the 50 % maximum surcharge = 58,50 € each.
    assert_eq!(amount, Money::from_cents(11_700));

    // 4. Hold the places.
    let left = reserve(zone.capacity, request.quantity)?;
    assert_eq!(left, zone.capacity - 2);

    let lines = vec![BookingLine {
        zone: request.zone.clone(),
        quantity: request.quantity,
        unit_price: Money::from_cents(5_850),
    }];
    assert_eq!(
        total(&lines),
        Some(amount),
        "booking total matches the quote"
    );

    let id = BookingId::from(Uuid::from_u128(1));
    let mut booking = Booking::new(id, lines, now() + Duration::minutes(10));
    assert!(!booking.is_overdue(now()));

    // 5. Pay and issue.
    booking.mark_paid()?;
    booking.mark_issued(request.quantity)?;
    assert_eq!(booking.status(), &BookingStatus::Issued { tickets: 2 });
    Ok(())
}

#[test]
fn an_unpaid_booking_expires_and_cannot_be_paid_later() {
    let lines = vec![BookingLine {
        zone: "stand".into(),
        quantity: 1,
        unit_price: Money::from_cents(3_500),
    }];
    let mut booking = Booking::new(BookingId::from(Uuid::from_u128(2)), lines, now());

    let later = now() + Duration::minutes(15);
    assert!(booking.is_overdue(later));
    booking.expire().unwrap();

    // The narrow error converts into the domain error with `?` / `From`.
    let error: BookingError = booking.mark_paid().unwrap_err().into();
    assert_eq!(error.to_string(), "invalid transition from Expired to Paid");
}

#[test]
fn asking_for_too_much_is_rejected_before_booking() {
    let catalog = Catalog::from_json(SEED).unwrap();
    let general = catalog
        .shows()
        .iter()
        .flat_map(|show| &show.sessions)
        .find_map(|session| match session.capacity {
            Capacity::General { capacity } => Some(capacity),
            _ => None,
        })
        .expect("the seed has a general admission session");

    assert_eq!(reserve(general, 8), Ok(general - 8));
    // The last place cannot be sold twice.
    assert_eq!(
        reserve(1, 2),
        Err(BookingError::InsufficientCapacity {
            requested: 2,
            available: 1,
        })
    );
    assert_eq!(
        reserve(general, 9),
        Err(BookingError::InvalidQuantity { max: 8 }),
        "the quantity is checked before the capacity"
    );
    assert!(
        "floor:9".parse::<LineRequest>().is_err(),
        "more than 8 tickets"
    );
}
