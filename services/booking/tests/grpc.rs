//! The gRPC service with a real client, a real server on an ephemeral port
//! and a real PostgreSQL.
//!
//! ```text
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//!     cargo test -p taquilla-booking --test grpc -- --ignored
//! ```

mod common;

use std::sync::Arc;
use std::time::Duration;

use chrono::TimeDelta;
use common::{now, session};
use sqlx::PgPool;
use taquilla_booking::{AvailabilityFeed, BookingConfig, BookingService, BookingStore};
use taquilla_domain::clock::ManualClock;
use taquilla_domain::show::ShowKind;
use taquilla_proto::booking::v1::booking_client::BookingClient;
use taquilla_proto::booking::v1::booking_server::BookingServer;
use taquilla_proto::booking::v1::{
    BookingState, CancelBookingRequest, ConfirmPaymentRequest, GetBookingRequest,
    ReserveTicketsRequest, WatchAvailabilityRequest,
};
use tokio::net::TcpListener;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::Code;
use tonic::transport::{Channel, Server};

/// Starts the service on `127.0.0.1:0` (the OS picks a free port) and
/// returns a client connected to it, plus the clock to move time.
async fn start(pool: PgPool) -> (BookingClient<Channel>, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock::new(now()));
    let service = BookingService::new(
        BookingStore::new(pool, BookingConfig::default()),
        AvailabilityFeed::default(),
        clock.clone(),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(
        Server::builder()
            .add_service(BookingServer::new(service))
            .serve_with_incoming(TcpListenerStream::new(listener)),
    );
    let client = BookingClient::connect(format!("http://{addr}"))
        .await
        .unwrap();
    (client, clock)
}

fn reserve(session: &impl ToString, quantity: u32, key: &str) -> ReserveTicketsRequest {
    ReserveTicketsRequest {
        session_id: session.to_string(),
        quantity,
        idempotency_key: key.into(),
    }
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn reserves_and_reads_back(pool: PgPool) {
    let session = session(&pool, ShowKind::Cinema, 10, 900).await;
    let (mut client, _) = start(pool).await;

    let booking = client
        .reserve_tickets(reserve(&session, 2, "k1"))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(booking.state(), BookingState::Pending);
    assert_eq!(booking.total_cents, 1_800);
    assert_eq!(
        booking.expires_at_unix,
        (now() + TimeDelta::minutes(10)).timestamp()
    );

    let read = client
        .get_booking(GetBookingRequest {
            booking_id: booking.id.clone(),
        })
        .await
        .unwrap()
        .into_inner();
    assert_eq!(read, booking);
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn domain_errors_become_status_codes(pool: PgPool) {
    let session = session(&pool, ShowKind::Cinema, 2, 900).await;
    let (mut client, _) = start(pool).await;

    let full = client.reserve_tickets(reserve(&session, 3, "k1")).await;
    assert_eq!(full.unwrap_err().code(), Code::ResourceExhausted);

    let bad_id = client
        .reserve_tickets(reserve(&"not-a-uuid", 1, "k2"))
        .await;
    assert_eq!(bad_id.unwrap_err().code(), Code::InvalidArgument);

    let no_key = client.reserve_tickets(reserve(&session, 1, " ")).await;
    assert_eq!(no_key.unwrap_err().code(), Code::InvalidArgument);

    let missing = client
        .get_booking(GetBookingRequest {
            booking_id: uuid::Uuid::new_v4().to_string(),
        })
        .await;
    assert_eq!(missing.unwrap_err().code(), Code::NotFound);
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn pay_then_cancel_follows_the_life_cycle(pool: PgPool) {
    let session = session(&pool, ShowKind::Sports, 10, 2_000).await;
    let (mut client, clock) = start(pool).await;
    let id = |booking: &taquilla_proto::booking::v1::BookingReply| booking.id.clone();

    let paid = client
        .reserve_tickets(reserve(&session, 1, "paid"))
        .await
        .unwrap()
        .into_inner();
    let confirmed = client
        .confirm_payment(ConfirmPaymentRequest {
            booking_id: id(&paid),
        })
        .await
        .unwrap()
        .into_inner();
    assert_eq!(confirmed.state(), BookingState::Paid);

    // Paying twice is not allowed by the domain's transition table.
    let again = client
        .confirm_payment(ConfirmPaymentRequest {
            booking_id: id(&paid),
        })
        .await;
    assert_eq!(again.unwrap_err().code(), Code::FailedPrecondition);

    // A paid booking can still be cancelled (a refund).
    let cancelled = client
        .cancel_booking(CancelBookingRequest {
            booking_id: id(&paid),
        })
        .await
        .unwrap()
        .into_inner();
    assert_eq!(cancelled.state(), BookingState::Cancelled);

    // Too late: the hold of a pending booking ended before the payment.
    let late = client
        .reserve_tickets(reserve(&session, 1, "late"))
        .await
        .unwrap()
        .into_inner();
    clock.advance(TimeDelta::minutes(11));
    let expired = client
        .confirm_payment(ConfirmPaymentRequest {
            booking_id: id(&late),
        })
        .await
        .unwrap_err();
    assert_eq!(expired.code(), Code::FailedPrecondition);
    assert!(
        expired.message().contains("Expired"),
        "{}",
        expired.message()
    );
}

/// The stream sends the current value at once, then every change.
#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn watchers_see_every_change(pool: PgPool) {
    let session = session(&pool, ShowKind::Concert, 10, 1_000).await;
    let (mut client, _) = start(pool).await;

    let mut changes = client
        .watch_availability(WatchAvailabilityRequest {
            session_id: session.to_string(),
        })
        .await
        .unwrap()
        .into_inner();
    let mut next = async || {
        tokio::time::timeout(Duration::from_secs(5), changes.message())
            .await
            .expect("no message in time")
            .unwrap()
            .expect("the stream ended")
            .available
    };

    assert_eq!(next().await, 10);
    let booking = client
        .reserve_tickets(reserve(&session, 4, "k1"))
        .await
        .unwrap()
        .into_inner();
    assert_eq!(next().await, 6);
    client
        .cancel_booking(CancelBookingRequest {
            booking_id: booking.id,
        })
        .await
        .unwrap();
    assert_eq!(next().await, 10);
}
