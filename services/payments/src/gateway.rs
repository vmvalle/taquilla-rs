//! The payment gateway: a slow call that can fail or take too long.

use std::future::Future;
use std::time::Duration;

use taquilla_domain::{BookingId, Money};
use thiserror::Error;

/// A confirmed charge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payment {
    /// Booking that was charged.
    pub booking: BookingId,
    /// Amount charged.
    pub amount: Money,
}

/// Why a charge did not go through.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum PaymentError {
    /// The gateway answered and said no.
    #[error("payment rejected by the gateway")]
    Rejected,
    /// The gateway did not answer in time. The charge may or may not have
    /// happened: the caller must check before retrying (see module 12).
    #[error("the gateway did not answer in time")]
    Timeout,
}

/// Something that can charge a booking.
///
/// `async fn` in traits is stable, but such a trait cannot be used as
/// `dyn PaymentGateway`. Writing the return type as `impl Future + Send`
/// instead of `async fn` lets us promise that the future can move between
/// threads, which `tokio::spawn` requires.
pub trait PaymentGateway: Send + Sync + 'static {
    /// Charges `amount` for `booking`.
    fn charge(
        &self,
        booking: BookingId,
        amount: Money,
    ) -> impl Future<Output = Result<Payment, PaymentError>> + Send;
}

/// A deterministic fake gateway: latency and outcome depend only on the
/// booking id, so tests are reproducible.
///
/// - Latency: 50 ms plus `id % 350` ms.
/// - Every id that is a multiple of 10 is rejected.
#[derive(Debug, Clone, Copy, Default)]
pub struct SimulatedGateway;

impl SimulatedGateway {
    /// How long the simulated gateway takes for `booking`.
    #[must_use]
    pub fn latency(booking: BookingId) -> Duration {
        let n = booking.as_uuid().as_u128();
        // `n % 350` is always below 350, so the conversion cannot fail.
        Duration::from_millis(50 + u64::try_from(n % 350).unwrap_or(0))
    }
}

impl PaymentGateway for SimulatedGateway {
    async fn charge(&self, booking: BookingId, amount: Money) -> Result<Payment, PaymentError> {
        // `tokio::time::sleep` yields the thread to other tasks while waiting.
        // `std::thread::sleep` here would block a whole runtime thread.
        tokio::time::sleep(Self::latency(booking)).await;
        if booking.as_uuid().as_u128().is_multiple_of(10) {
            Err(PaymentError::Rejected)
        } else {
            Ok(Payment { booking, amount })
        }
    }
}

/// Charges with a deadline. If the gateway takes longer than `limit`, the
/// charge future is dropped (which cancels it) and the result is
/// [`PaymentError::Timeout`].
///
/// # Errors
/// Whatever the gateway returns, or [`PaymentError::Timeout`].
pub async fn charge_with_timeout<G: PaymentGateway>(
    gateway: &G,
    booking: BookingId,
    amount: Money,
    limit: Duration,
) -> Result<Payment, PaymentError> {
    tokio::time::timeout(limit, gateway.charge(booking, amount))
        .await
        .map_err(|_elapsed| PaymentError::Timeout)?
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn id(n: u128) -> BookingId {
        BookingId::from(Uuid::from_u128(n))
    }

    #[test]
    fn latency_is_deterministic() {
        assert_eq!(SimulatedGateway::latency(id(0)), Duration::from_millis(50));
        assert_eq!(
            SimulatedGateway::latency(id(349)),
            Duration::from_millis(399)
        );
        assert_eq!(
            SimulatedGateway::latency(id(350)),
            Duration::from_millis(50)
        );
    }

    // `start_paused`: Tokio's clock is frozen and jumps forward whenever all
    // tasks are waiting on timers. A 400 ms charge takes no real time.
    #[tokio::test(start_paused = true)]
    async fn charges_and_rejections() {
        let gateway = SimulatedGateway;
        let amount = Money::from_cents(4_500);
        assert_eq!(
            gateway.charge(id(7), amount).await,
            Ok(Payment {
                booking: id(7),
                amount
            })
        );
        assert_eq!(
            gateway.charge(id(20), amount).await,
            Err(PaymentError::Rejected)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn timeout_without_waiting_for_real() {
        let real_start = std::time::Instant::now();
        let slow = id(349); // 399 ms
        let result = charge_with_timeout(
            &SimulatedGateway,
            slow,
            Money::from_cents(100),
            Duration::from_millis(200),
        )
        .await;
        assert_eq!(result, Err(PaymentError::Timeout));
        assert!(
            real_start.elapsed() < Duration::from_millis(100),
            "virtual time"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_deadline_is_exact() {
        let gateway = SimulatedGateway;
        // 150 ms gateway (id 100 would be rejected, 101 is 151 ms).
        let task = tokio::spawn(async move {
            charge_with_timeout(
                &gateway,
                id(101),
                Money::from_cents(100),
                Duration::from_millis(200),
            )
            .await
        });
        tokio::time::advance(Duration::from_millis(150)).await;
        assert!(!task.is_finished(), "151 ms not elapsed yet");
        tokio::time::advance(Duration::from_millis(1)).await;
        tokio::task::yield_now().await;
        assert!(task.await.unwrap().is_ok());
    }
}
