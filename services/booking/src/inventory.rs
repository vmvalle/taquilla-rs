//! Booking's own copy of what it sells: one row of `inventory` per session.
//!
//! The catalog owns shows and sessions; booking owns the places sold. Each
//! `ShowPublished` event brings the capacity, price and kind of every new
//! session, and [`stock`] stores them. From then on, booking never reads the
//! catalog's tables: the two services share only events.

use sqlx::{PgConnection, PgPool};
use taquilla_domain::BookingError;
use taquilla_domain::show::Show;
use taquilla_events::PublishedSession;

use crate::store::storage;

/// Adds the sessions of a published show to the inventory, with nothing
/// sold. Returns how many were new.
///
/// Idempotent: a session already in stock is left as it is, so the same
/// event delivered twice (or a session copied by the migration and then
/// announced again) never resets its sales.
///
/// # Errors
/// [`BookingError::Storage`] if the database fails.
pub async fn stock(
    tx: &mut PgConnection,
    sessions: &[PublishedSession],
) -> Result<u64, BookingError> {
    if sessions.is_empty() {
        return Ok(0);
    }
    // Parallel arrays and `unnest`: every session in one statement, as the
    // catalog does when it stores them (chapter 11).
    let mut ids = Vec::with_capacity(sessions.len());
    let mut kinds = Vec::with_capacity(sessions.len());
    let mut capacities = Vec::with_capacity(sessions.len());
    let mut prices = Vec::with_capacity(sessions.len());
    for session in sessions {
        ids.push(*session.session_id.as_uuid());
        // `as_str` returns a `&'static str`: nothing to copy.
        kinds.push(session.kind.as_str());
        capacities.push(
            i32::try_from(session.capacity)
                .map_err(|_| BookingError::Storage("capacity out of range".into()))?,
        );
        prices.push(session.price_cents);
    }
    let inserted = sqlx::query!(
        "insert into inventory (session_id, kind, capacity, price_cents)
         select * from unnest($1::uuid[], $2::text[], $3::int4[], $4::int8[])
         on conflict (session_id) do nothing",
        &ids,
        &kinds as &[&str],
        &capacities,
        &prices,
    )
    .execute(&mut *tx)
    .await
    .map_err(storage)?;
    Ok(inserted.rows_affected())
}

/// Stocks the sessions of `show` as if its `ShowPublished` had just been
/// delivered. For tests, examples and benchmarks that publish a show and
/// sell it in the same process, without the bus.
///
/// # Errors
/// [`BookingError::Storage`] if the database fails.
pub async fn stock_show(pool: &PgPool, show: &Show) -> Result<u64, BookingError> {
    let mut conn = pool.acquire().await.map_err(storage)?;
    stock(&mut conn, &PublishedSession::of(show)).await
}
