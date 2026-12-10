//! Payments service: charges bookings through a (simulated) gateway with a
//! bounded number of charges in flight, and expires unpaid bookings in the
//! background. Everything here is `async` and runs on Tokio.

pub mod clock;
pub mod expiration;
pub mod gateway;
pub mod queue;
