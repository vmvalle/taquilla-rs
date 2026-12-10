//! Background job that expires bookings nobody paid in time.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use taquilla_domain::BookingId;
use taquilla_domain::booking::Booking;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

use taquilla_domain::clock::Clock;

/// Pending bookings shared between the expiration job and whoever adds them.
///
/// A `std::sync::Mutex`, not `tokio::sync::Mutex`: the lock is only held for
/// a quick in-memory pass and **never across an `.await`**. Tokio's own
/// documentation recommends the standard mutex in that case; the async one
/// is for locks that must stay held while awaiting.
pub type PendingBookings = Arc<Mutex<Vec<Booking>>>;

/// Removes the bookings that are overdue at `now`, marks them expired and
/// returns their ids.
pub fn expire_overdue(
    pending: &Mutex<Vec<Booking>>,
    now: chrono::DateTime<chrono::Utc>,
) -> Vec<BookingId> {
    // A poisoned lock means another thread panicked while holding it. The
    // vector is still structurally valid (each operation on it is atomic
    // from our point of view), so we keep going with the data inside.
    let mut bookings = pending.lock().unwrap_or_else(PoisonError::into_inner);
    let mut expired = Vec::new();
    bookings.retain_mut(|booking| {
        if booking.is_overdue(now) && booking.expire().is_ok() {
            expired.push(booking.id);
            false
        } else {
            true
        }
    });
    expired
}

/// Runs [`expire_overdue`] every `period` until `token` is cancelled, and
/// returns how many bookings it expired.
///
/// `select!` waits for whichever happens first: the next tick or the
/// cancellation. The losing branch is dropped, which is safe here because
/// neither `tick()` nor `cancelled()` loses anything when dropped.
pub async fn expiration_loop<C: Clock>(
    pending: PendingBookings,
    clock: Arc<C>,
    period: Duration,
    token: CancellationToken,
) -> usize {
    let mut ticker = tokio::time::interval(period);
    // If the job falls behind, do not fire a burst of ticks to catch up.
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut total = 0;
    loop {
        tokio::select! {
            _ = ticker.tick() => {
                let expired = expire_overdue(&pending, clock.now());
                if !expired.is_empty() {
                    tracing::info!(count = expired.len(), ?expired, "bookings expired");
                    total += expired.len();
                }
            }
            () = token.cancelled() => {
                tracing::info!(total, "expiration job stopped");
                break total;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeDelta, TimeZone, Utc};
    use taquilla_domain::Money;
    use taquilla_domain::booking::{BookingLine, BookingStatus};
    use uuid::Uuid;

    use super::*;
    use taquilla_domain::clock::ManualClock;

    fn start() -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2027, 3, 14, 20, 0, 0).unwrap()
    }

    fn pending(n: u128, minutes: i64) -> Booking {
        let lines = vec![BookingLine {
            zone: "floor".into(),
            quantity: 1,
            unit_price: Money::from_cents(4_500),
        }];
        Booking::new(
            BookingId::from(Uuid::from_u128(n)),
            lines,
            start() + TimeDelta::minutes(minutes),
        )
    }

    #[test]
    fn removes_only_overdue_bookings() {
        let store = Mutex::new(vec![pending(1, 1), pending(2, 5), pending(3, 10)]);
        let expired = expire_overdue(&store, start() + TimeDelta::minutes(6));
        assert_eq!(
            expired,
            [
                BookingId::from(Uuid::from_u128(1)),
                BookingId::from(Uuid::from_u128(2))
            ]
        );
        let left = store.lock().unwrap();
        assert_eq!(left.len(), 1);
        assert!(matches!(left[0].status(), BookingStatus::Pending { .. }));
    }

    #[tokio::test(start_paused = true)]
    async fn the_loop_follows_the_injected_clock_and_stops_on_cancel() {
        let store: PendingBookings = Arc::new(Mutex::new(vec![
            pending(1, 1),
            pending(2, 5),
            pending(3, 10),
        ]));
        let clock = Arc::new(ManualClock::new(start()));
        let token = CancellationToken::new();
        let job = tokio::spawn(expiration_loop(
            Arc::clone(&store),
            Arc::clone(&clock),
            Duration::from_secs(1),
            token.clone(),
        ));

        // Tokio time passes (ticks happen) but the business clock does not:
        // nothing expires.
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert_eq!(store.lock().unwrap().len(), 3);

        // Six business minutes later, the next tick expires two bookings.
        clock.advance(TimeDelta::minutes(6));
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(store.lock().unwrap().len(), 1);

        token.cancel();
        assert_eq!(job.await.unwrap(), 2);
    }
}
