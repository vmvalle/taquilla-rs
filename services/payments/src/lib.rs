//! Payments service: charges bookings through a (simulated) gateway.
//!
//! Chapter 09 built the gateway, a bounded charge queue and an expiration
//! job, all in memory (see `examples/charge_queue.rs`). From chapter 15 the
//! service is a consumer of the sale saga ([`saga`]).

pub mod expiration;
pub mod gateway;
pub mod queue;
pub mod saga;
