//! Charges arrive through a channel and are processed concurrently, with a
//! limit on how many are in flight at once.

use std::sync::Arc;
use std::time::Duration;

use taquilla_domain::{BookingId, Money};
use tokio::sync::{Semaphore, mpsc};
use tokio::task::{JoinError, JoinSet};
use tokio_util::sync::CancellationToken;

use crate::gateway::{Payment, PaymentError, PaymentGateway, charge_with_timeout};

/// A charge waiting to be processed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChargeRequest {
    /// Booking to charge.
    pub booking: BookingId,
    /// Amount to charge.
    pub amount: Money,
}

/// Limits of the queue.
#[derive(Debug, Clone, Copy)]
pub struct QueueConfig {
    /// Maximum number of charges in flight at the same time.
    pub max_in_flight: usize,
    /// Deadline for each charge.
    pub timeout: Duration,
}

impl Default for QueueConfig {
    fn default() -> Self {
        Self {
            max_in_flight: 50,
            timeout: Duration::from_secs(2),
        }
    }
}

/// What happened to the charges the queue received.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    /// Charges confirmed by the gateway.
    pub paid: usize,
    /// Charges the gateway refused.
    pub rejected: usize,
    /// Charges that hit the deadline.
    pub timed_out: usize,
    /// Charge tasks that panicked.
    pub panicked: usize,
    /// Requests still in the channel when the queue shut down.
    pub not_started: usize,
}

impl Summary {
    fn record(&mut self, outcome: Result<Result<Payment, PaymentError>, JoinError>) {
        match outcome {
            Ok(Ok(payment)) => {
                tracing::debug!(booking = %payment.booking, amount = %payment.amount, "payment confirmed");
                self.paid += 1;
            }
            Ok(Err(PaymentError::Rejected)) => self.rejected += 1,
            Ok(Err(PaymentError::Timeout)) => self.timed_out += 1,
            // A panic inside a task does not bring the runtime down: it
            // arrives here as a `JoinError`. It is counted, not ignored.
            Err(error) => {
                tracing::error!(%error, "charge task failed");
                self.panicked += 1;
            }
        }
    }

    /// Charges that finished, one way or another.
    #[must_use]
    pub const fn finished(&self) -> usize {
        self.paid + self.rejected + self.timed_out + self.panicked
    }
}

/// Processes charges until the channel closes or `shutdown` is cancelled.
///
/// - At most `config.max_in_flight` charges run at once: each task holds a
///   semaphore permit, and the loop waits for a free one before taking the
///   next request.
/// - On shutdown it stops taking requests, counts the ones left in the
///   channel as `not_started`, and **waits for the charges in flight**: a
///   customer is never charged without the result being recorded.
pub async fn process_charges<G: PaymentGateway>(
    mut requests: mpsc::Receiver<ChargeRequest>,
    gateway: Arc<G>,
    config: QueueConfig,
    shutdown: CancellationToken,
) -> Summary {
    let permits = Arc::new(Semaphore::new(config.max_in_flight));
    let mut tasks = JoinSet::new();
    let mut summary = Summary::default();

    loop {
        // Collect finished tasks so the set does not grow forever.
        while let Some(outcome) = tasks.try_join_next() {
            summary.record(outcome);
        }

        // Both `acquire_owned` and `recv` are cancel safe: if shutdown wins
        // the race, no permit and no request is lost.
        let permit = tokio::select! {
            () = shutdown.cancelled() => break,
            permit = Arc::clone(&permits).acquire_owned() => match permit {
                Ok(permit) => permit,
                Err(_closed) => break, // nobody closes it, but no panic path either
            },
        };
        let request = tokio::select! {
            () = shutdown.cancelled() => break,
            request = requests.recv() => match request {
                Some(request) => request,
                None => break, // every sender is gone: no more work
            },
        };

        let gateway = Arc::clone(&gateway);
        tasks.spawn(async move {
            let outcome =
                charge_with_timeout(&*gateway, request.booking, request.amount, config.timeout)
                    .await;
            drop(permit); // frees the slot for the next charge
            outcome
        });
    }

    requests.close();
    while requests.try_recv().is_ok() {
        summary.not_started += 1;
    }
    while let Some(outcome) = tasks.join_next().await {
        summary.record(outcome);
    }
    tracing::info!(?summary, "charge queue stopped");
    summary
}
