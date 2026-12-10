//! Compares the three booking strategies under the same load and prints a
//! Markdown table (the one in `docs/estrategias-reserva.md`).
//!
//! ```text
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//!     cargo run --release -p taquilla-booking --example strategies
//! ```
//!
//! Two scenarios: **hot**, every buyer wants the same session (one row, the
//! worst case for contention), and **spread**, buyers spread over 50
//! sessions.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use anyhow::Context;
use chrono::{TimeDelta, Utc};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use taquilla_booking::{
    BookingConfig, BookingRequest, BookingStore, MIGRATOR, Strategy, inventory,
};
use taquilla_catalog::PgRepository;
use taquilla_catalog::repository::CatalogRepository;
use taquilla_domain::show::{Capacity, Session, Show, ShowKind};
use taquilla_domain::{BookingError, Money, SessionId, ShowId};
use tokio::task::JoinSet;
use uuid::Uuid;

const BUYERS: u32 = 4_000;
const POOL_SIZE: u32 = 20;
const CLIENTS: u32 = POOL_SIZE;

struct Outcome {
    elapsed: Duration,
    latencies: Vec<Duration>,
    booked: u32,
    rejected: u32,
    failed: u32,
    retries: u32,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let url = std::env::var("DATABASE_URL").context("DATABASE_URL is required")?;
    let pool = PgPoolOptions::new()
        .max_connections(POOL_SIZE)
        .connect(&url)
        .await?;
    MIGRATOR.run(&pool).await?;

    println!(
        "{BUYERS} buyers, 1 place each, {CLIENTS} concurrent clients, pool of {POOL_SIZE} connections, {} CPUs\n",
        std::thread::available_parallelism().map_or(1, usize::from)
    );
    println!("| Scenario | Strategy | Requests/s | p50 | p95 | p99 | Booked | Retries | Failed |");
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|");
    for (scenario, sessions, places) in [("hot", 1, 2_000), ("spread", 50, 40)] {
        for strategy in [
            Strategy::Atomic,
            Strategy::Pessimistic,
            Strategy::Optimistic { max_retries: 10 },
        ] {
            let (show, ids) = publish(&pool, sessions, places).await?;
            let outcome = run(&pool, strategy, &ids).await;
            cleanup(&pool, show, &ids).await?;
            print_row(scenario, strategy, &outcome);
        }
    }
    Ok(())
}

async fn publish(
    pool: &PgPool,
    sessions: usize,
    places: u32,
) -> anyhow::Result<(ShowId, Vec<SessionId>)> {
    let ids: Vec<SessionId> = (0..sessions)
        .map(|_| SessionId::from(Uuid::new_v4()))
        .collect();
    let show = Show {
        id: ShowId::from(Uuid::new_v4()),
        title: "Benchmark".into(),
        kind: ShowKind::Sports,
        city: "Madrid".into(),
        venue: "Banco de pruebas".into(),
        description: None,
        sessions: ids
            .iter()
            .map(|&id| Session {
                id,
                starts_at: Utc::now() + TimeDelta::days(30),
                price: Money::from_cents(2_000),
                capacity: Capacity::General { capacity: places },
            })
            .collect(),
    };
    let id = show.id;
    // The catalog stores it; booking stocks its sessions, as its consumer
    // would when the `ShowPublished` event arrived.
    inventory::stock_show(pool, &show).await?;
    PgRepository::new(pool.clone()).publish(show).await?;
    Ok((id, ids))
}

async fn run(pool: &PgPool, strategy: Strategy, sessions: &[SessionId]) -> Outcome {
    let store = BookingStore::new(
        pool.clone(),
        BookingConfig {
            strategy,
            ..BookingConfig::default()
        },
    );
    // A closed loop: `CLIENTS` concurrent clients, each sending its next
    // request when the previous one answers. Spawning all the buyers at once
    // would measure the wait for a pool connection, not the booking.
    let next = Arc::new(AtomicU32::new(0));
    let sessions: Arc<[SessionId]> = sessions.into();
    let started = Instant::now();
    let mut clients = JoinSet::new();
    for _ in 0..CLIENTS {
        let (store, next, sessions) = (store.clone(), Arc::clone(&next), Arc::clone(&sessions));
        clients.spawn(async move {
            let mut done = Vec::new();
            loop {
                let buyer = next.fetch_add(1, Ordering::Relaxed);
                if buyer >= BUYERS {
                    break done;
                }
                let session = sessions[buyer as usize % sessions.len()];
                let request = BookingRequest {
                    session,
                    quantity: 1,
                    idempotency_key: format!("{session}-{buyer}"),
                    correlation_id: None,
                };
                let start = Instant::now();
                let result = store.reserve(&request, Utc::now()).await;
                done.push((start.elapsed(), result));
            }
        });
    }
    let results: Vec<_> = clients.join_all().await.into_iter().flatten().collect();

    let mut outcome = Outcome {
        elapsed: Duration::ZERO,
        latencies: Vec::with_capacity(BUYERS as usize),
        booked: 0,
        rejected: 0,
        failed: 0,
        retries: 0,
    };
    for (latency, result) in results {
        outcome.latencies.push(latency);
        match result {
            Ok(reservation) => {
                outcome.booked += reservation.quantity;
                outcome.retries += reservation.retries;
            }
            Err(BookingError::InsufficientCapacity { .. }) => outcome.rejected += 1,
            Err(_) => outcome.failed += 1,
        }
    }
    outcome.elapsed = started.elapsed();
    outcome.latencies.sort_unstable();
    outcome
}

async fn cleanup(pool: &PgPool, show: ShowId, sessions: &[SessionId]) -> anyhow::Result<()> {
    let ids: Vec<Uuid> = sessions.iter().map(|id| *id.as_uuid()).collect();
    sqlx::query("delete from bookings where session_id = any($1)")
        .bind(&ids)
        .execute(pool)
        .await?;
    sqlx::query("delete from inventory where session_id = any($1)")
        .bind(&ids)
        .execute(pool)
        .await?;
    sqlx::query("delete from shows where id = $1")
        .bind(show.as_uuid())
        .execute(pool)
        .await?;
    Ok(())
}

fn percentile(sorted: &[Duration], percent: usize) -> Duration {
    let index = (sorted.len() * percent / 100).min(sorted.len().saturating_sub(1));
    sorted.get(index).copied().unwrap_or_default()
}

fn print_row(scenario: &str, strategy: Strategy, outcome: &Outcome) {
    let per_second = f64::from(BUYERS) / outcome.elapsed.as_secs_f64();
    let ms = |percent| percentile(&outcome.latencies, percent).as_secs_f64() * 1_000.0;
    println!(
        "| {scenario} | {strategy} | {per_second:.0} | {:.1} ms | {:.1} ms | {:.1} ms | {} | {} | {} |",
        ms(50),
        ms(95),
        ms(99),
        outcome.booked,
        outcome.retries,
        outcome.failed,
    );
}
