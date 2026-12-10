//! Expired bookings give their places back.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use taquilla_domain::BookingError;
use taquilla_domain::clock::Clock;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

use crate::store::storage;

/// Bookings released by one call to [`release_expired`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Released {
    /// Bookings marked as expired.
    pub bookings: u64,
    /// Places returned to their sessions.
    pub places: u64,
}

/// Marks as expired up to `batch` pending bookings whose hold ended at
/// `now`, and returns their places to the sessions, in **one statement**.
///
/// `for update skip locked` takes only rows nobody else has locked: two
/// copies of this job (two replicas of the service) share the work instead
/// of waiting for each other, and a booking being paid right now is
/// skipped until the next pass.
///
/// # Errors
/// [`BookingError::Storage`] if the database fails.
pub async fn release_expired(
    pool: &PgPool,
    now: DateTime<Utc>,
    batch: i64,
) -> Result<Released, BookingError> {
    // Data-modifying CTEs: `expired` changes `bookings`, `restored` changes
    // `sessions`, and the final `select` reports. All in one statement, so
    // in one transaction.
    let row = sqlx::query!(
        r#"with expired as (
               update bookings b
                  set status = 'expired'
                where b.id in (select id
                                 from bookings
                                where status = 'pending' and expires_at <= $1
                                order by expires_at
                                limit $2
                                  for update skip locked)
            returning b.session_id, b.quantity
           ), released as (
               select session_id, sum(quantity)::int4 as places
                 from expired
                group by session_id
           ), restored as (
               update sessions s
                  set sold = s.sold - r.places
                 from released r
                where s.id = r.session_id
            returning r.places
           )
           select (select count(*) from expired) as "bookings!",
                  (select coalesce(sum(places), 0) from restored) as "places!""#,
        now,
        batch,
    )
    .fetch_one(pool)
    .await
    .map_err(storage)?;
    Ok(Released {
        bookings: u64::try_from(row.bookings).unwrap_or(0),
        places: u64::try_from(row.places).unwrap_or(0),
    })
}

/// Runs [`release_expired`] every `period` until `token` is cancelled: the
/// same loop as the payments job of chapter 09, now against the database.
/// Returns how many bookings it expired.
pub async fn expiration_loop<C: Clock + ?Sized>(
    pool: PgPool,
    clock: Arc<C>,
    period: Duration,
    token: CancellationToken,
) -> u64 {
    let mut ticker = tokio::time::interval(period);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut total = 0;
    loop {
        tokio::select! {
            _ = ticker.tick() => {
                match release_expired(&pool, clock.now(), 500).await {
                    Ok(released) if released.bookings > 0 => {
                        tracing::info!(bookings = released.bookings, places = released.places, "bookings expired");
                        total += released.bookings;
                    }
                    // Nothing expired, or the database failed (already logged
                    // by `storage`): try again on the next tick.
                    Ok(_) | Err(_) => {}
                }
            }
            () = token.cancelled() => {
                tracing::info!(total, "expiration job stopped");
                break total;
            }
        }
    }
}
