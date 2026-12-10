//! Tickets service: issues the tickets of paid bookings, signed so that they
//! cannot be forged, and lets each one in at the door **once**.
//!
//! - [`signing`]: HMAC-SHA256 codes with key rotation.
//! - [`saga`]: the `tickets` consumer (`BookingPaid` → `TicketIssued`).
//! - [`api`]: REST API with the QR and the door validation.

pub mod api;
pub mod saga;
pub mod signing;
