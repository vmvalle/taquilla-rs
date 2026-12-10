//! Availability changes, broadcast to every gRPC client watching a session.

use tokio::sync::broadcast;

use crate::store::SessionAvailability;

/// A `tokio::sync::broadcast` channel: every subscriber gets every message.
///
/// The channel keeps the last `capacity` messages. A subscriber that falls
/// further behind does not slow anyone down: it loses the oldest messages
/// and is told how many (`RecvError::Lagged`). For availability that is
/// fine, because only the latest value matters.
#[derive(Debug, Clone)]
pub struct AvailabilityFeed {
    sender: broadcast::Sender<SessionAvailability>,
}

impl AvailabilityFeed {
    /// A feed that buffers up to `capacity` changes per subscriber.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity);
        Self { sender }
    }

    /// Announces a change. With no subscribers the message is dropped,
    /// which is not an error.
    pub fn publish(&self, availability: SessionAvailability) {
        let _ = self.sender.send(availability);
    }

    /// A receiver of the changes published from now on.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<SessionAvailability> {
        self.sender.subscribe()
    }
}

impl Default for AvailabilityFeed {
    fn default() -> Self {
        Self::new(1_024)
    }
}
