//! Booking service: sells places of a session **without overselling**, even
//! with thousands of buyers at once.
//!
//! Rust rules out data races at compile time, but not logical races: two
//! requests that both read "5 places left" and both sell 5. That is solved
//! with data design and transactions, in [`store`], with three strategies
//! to compare ([`Strategy`]). [`quota`] shows the same problem in memory with
//! atomics.

pub mod expiration;
pub mod feed;
pub mod grpc;
pub mod quota;
pub mod saga;
pub mod store;
pub mod strategy;

pub use feed::AvailabilityFeed;
pub use grpc::BookingService;
pub use saga::BookingHandler;
pub use store::{
    BookingConfig, BookingRequest, BookingState, BookingStore, MIGRATOR, Reservation,
    SessionAvailability, Settlement,
};
pub use strategy::Strategy;
