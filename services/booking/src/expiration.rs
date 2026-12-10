//! Expired bookings give their places back.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use taquilla_domain::clock::Clock;
use taquilla_domain::{BookingError, BookingId};
use taquilla_events::{DomainEvent, Envelope, outbox};
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::feed::AvailabilityFeed;
use crate::store::{SessionAvailability, storage};

/// Bookings released by one call to [`release_expired`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Released {
    /// Bookings marked as expired.
    pub bookings: u64,
    /// Places returned to their sessions.
    pub places: u64,
    /// The sessions that got places back, with their new availability.
    pub sessions: Vec<SessionAvailability>,
}

/// Marks as expired up to `batch` pending bookings whose hold ended at
/// `now`, and returns their places to the sessions, in **one statement**.
/// The `BookingExpired` events go to the outbox in the same transaction.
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
    // `inventory`, and the final `select` reports. All in one statement, so
    // in one atomic change.
    let mut tx = pool.begin().await.map_err(storage)?;
    let rows = sqlx::query!(
        r#"with expired as (
               update bookings b
                  set status = 'expired'
                where b.id in (select id
                                 from bookings
                                where status = 'pending' and expires_at <= $1
                                order by expires_at
                                limit $2
                                  for update skip locked)
            returning b.id, b.session_id, b.quantity
           ), released as (
               select session_id, sum(quantity)::int4 as places
                 from expired
                group by session_id
           ), restored as (
               update inventory i
                  set sold = i.sold - r.places
                 from released r
                where i.session_id = r.session_id
            returning i.session_id, i.capacity, i.sold, r.places
           )
           select session_id as "session!", capacity as "capacity!", sold as "sold!", places as "places!",
                  (select array_agg(id) from expired) as "expired!: Vec<Uuid>"
             from restored"#,
        now,
        batch,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(storage)?;

    // Every row carries the same list of expired bookings.
    let expired = rows
        .first()
        .map(|row| row.expired.as_slice())
        .unwrap_or_default();
    let events: Vec<_> = expired
        .iter()
        .map(|&id| {
            let event = DomainEvent::BookingExpired {
                booking_id: BookingId::from(id),
            };
            Envelope::new(event, None, now)
        })
        .collect();
    outbox::enqueue(&mut tx, &events).await.map_err(storage)?;
    tx.commit().await.map_err(storage)?;

    let mut released = Released {
        bookings: events.len() as u64,
        ..Released::default()
    };
    for row in rows {
        released.places += u64::try_from(row.places).unwrap_or(0);
        released.sessions.push(SessionAvailability::from_columns(
            row.session,
            row.capacity,
            row.sold,
        ));
    }
    Ok(released)
}

/// Runs [`release_expired`] every `period` until `token` is cancelled: the
/// same loop as the payments job of chapter 09, now against the database.
/// Every session that gets places back is announced on `feed`.
/// Returns how many bookings it expired.
pub async fn expiration_loop<C: Clock + ?Sized>(
    pool: PgPool,
    clock: Arc<C>,
    period: Duration,
    feed: AvailabilityFeed,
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
                        for availability in released.sessions {
                            feed.publish(availability);
                        }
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
