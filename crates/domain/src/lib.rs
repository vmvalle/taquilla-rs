//! Taquilla domain: pure types and business rules, without I/O.
//!
//! The public API is deliberately small. Modules that group a concept with
//! several types are public (`taquilla_domain::show::Capacity`); single
//! types that everybody uses are re-exported at the root
//! (`taquilla_domain::Money`), and their modules stay private, so they can
//! be reorganized without breaking anyone.
//!
//! ```
//! use taquilla_domain::{BookingId, Money, ShowId};
//!
//! let price = Money::from_cents(4_500);
//! assert_eq!(price.to_string(), "45.00 EUR");
//! let id: ShowId = "5b0f6a1e-0000-4000-8000-000000000001".parse()?;
//! assert_ne!(id.as_uuid(), BookingId::from(uuid::Uuid::nil()).as_uuid());
//! # Ok::<(), uuid::Error>(())
//! ```

// Every public item must be documented: `cargo doc` is the manual of the
// crate, and CI turns this warning into an error.
#![warn(missing_docs)]

// Private modules: only what is re-exported below is reachable from outside.
mod error;
mod ids;
mod money;
mod repository;

// Public modules: cohesive groups of types, used through their path.
pub mod booking;
pub mod catalog;
pub mod clock;
pub mod pricing;
pub mod query;
pub mod show;
pub mod text;
pub mod typestate;

// The facade: the names most callers need, at the root of the crate.
pub use error::{
    BookingError, LineRequest, MAX_TICKETS_PER_BOOKING, ParseLineError, reserve, validate_quantity,
};
pub use ids::{BookingId, SessionId, ShowId};
pub use money::Money;
pub use repository::{InMemoryShowRepository, PublishError, ShowRepository, publish, validate};

/// Returns the human-readable version of the platform.
///
/// The return type is `&'static str`: a borrowed string slice that lives for
/// the whole program because it points into the binary's read-only data.
///
/// ```
/// assert_eq!(taquilla_domain::version(), "taquilla 0.1");
/// ```
#[must_use]
pub const fn version() -> &'static str {
    "taquilla 0.1"
}

/// Ownership mistakes made on purpose. Every snippet in this page is compiled
/// by `cargo test` and must fail with the documented error code.
#[doc = include_str!("../../../docs/curso/errores-ownership.md")]
pub mod ownership_errors {}

/// Lifetime and shared-state mistakes made on purpose, checked the same way.
#[doc = include_str!("../../../docs/curso/errores-lifetimes.md")]
pub mod lifetime_errors {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_stable() {
        assert_eq!(version(), "taquilla 0.1");
    }
}
