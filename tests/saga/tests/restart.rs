//! Payments stops half way through a batch and starts again: the durable
//! consumer picks up where it left, with no charge lost or repeated.
//!
//! ```text
//! docker compose up -d postgres nats
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//! NATS_URL=nats://localhost:4222 \
//!     cargo test -p taquilla-saga-tests --test restart -- --ignored
//! ```

use std::sync::Arc;
use std::time::Duration;

use async_nats::jetstream::consumer::pull;
use sqlx::PgPool;
use taquilla_booking::{BookingConfig, BookingRequest, BookingStore};
use taquilla_domain::clock::{Clock, ManualClock};
use taquilla_events::bus::{JetStreamPublisher, STREAM, ensure_stream};
use taquilla_events::consumer::{RetryPolicy, run};
use taquilla_events::outbox::publish_pending;
use taquilla_payments::saga::{PaymentsHandler, SUBJECTS};
use taquilla_saga_tests::{ScriptedGateway, session, start};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const BOOKINGS: u32 = 20;

async fn charged(pool: &PgPool) -> i64 {
    sqlx::query_scalar("select count(*) from charges")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL and NATS"]
async fn payments_restarts_mid_batch_without_losing_or_repeating_charges(pool: PgPool) {
    let url = std::env::var("NATS_URL").unwrap_or_else(|_| "nats://localhost:4222".into());
    let js = async_nats::jetstream::new(async_nats::connect(&url).await.unwrap());
    let stream = ensure_stream(&js).await.unwrap();
    stream.purge().await.unwrap();

    // Twenty bookings, their `SeatsReserved` relayed to JetStream.
    let clock = Arc::new(ManualClock::new(start()));
    let store = BookingStore::new(pool.clone(), BookingConfig::default());
    let session = session(&pool, 100).await;
    for n in 0..BOOKINGS {
        let request = BookingRequest {
            session,
            quantity: 1,
            idempotency_key: format!("restart-{n}"),
            correlation_id: None,
        };
        store.reserve(&request, clock.now()).await.unwrap();
    }
    publish_pending(&pool, &JetStreamPublisher::new(js.clone()), 100)
        .await
        .unwrap();

    // A durable consumer with a short `ack_wait`, so that the messages the
    // first run had fetched but not acknowledged come back quickly.
    let name = format!("payments-restart-{}", Uuid::new_v4().simple());
    let config = pull::Config {
        durable_name: Some(name.clone()),
        filter_subjects: SUBJECTS.iter().map(|&s| s.to_owned()).collect(),
        ack_wait: Duration::from_secs(1),
        ..Default::default()
    };
    let gateway = ScriptedGateway::default();
    gateway.slow_down(Duration::from_millis(40));
    let handler = Arc::new(PaymentsHandler::new(
        gateway.clone(),
        Duration::from_secs(1),
        clock.clone(),
    ));

    let start_run = |token: CancellationToken| {
        let (js, pool, handler, config) =
            (js.clone(), pool.clone(), handler.clone(), config.clone());
        let name = name.clone();
        tokio::spawn(async move {
            let consumer = js
                .get_stream(STREAM)
                .await
                .unwrap()
                .get_or_create_consumer(&name, config)
                .await
                .unwrap();
            run(
                &js,
                consumer,
                &name,
                &pool,
                &*handler,
                RetryPolicy::default(),
                token,
            )
            .await
            .unwrap();
        })
    };

    // First run: stop it once a few charges are done.
    let first = CancellationToken::new();
    let task = start_run(first.clone());
    while charged(&pool).await < 5 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    first.cancel();
    task.await.unwrap();
    let after_stop = charged(&pool).await;
    assert!(
        after_stop < i64::from(BOOKINGS),
        "stopped half way: {after_stop}"
    );

    // Second run: the same durable consumer carries on.
    let second = CancellationToken::new();
    let task = start_run(second.clone());
    tokio::time::timeout(Duration::from_secs(20), async {
        while charged(&pool).await < i64::from(BOOKINGS) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("every booking charged after the restart");
    // Let any late redelivery arrive: it must not charge again.
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    second.cancel();
    task.await.unwrap();

    assert_eq!(charged(&pool).await, i64::from(BOOKINGS));
    assert_eq!(gateway.total_charges(), BOOKINGS, "no charge made twice");
    let processed: i64 =
        sqlx::query_scalar("select count(*) from processed_events where consumer = $1")
            .bind(&name)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(processed, i64::from(BOOKINGS));
    js.delete_consumer_from_stream(&name, STREAM).await.unwrap();
}
