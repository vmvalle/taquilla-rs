//! Taquilla domain: pure types and business rules, without I/O.

pub mod booking;
pub mod catalog;
pub mod error;
pub mod ids;
pub mod money;
pub mod pricing;
pub mod repository;
pub mod show;
pub mod text;
pub mod typestate;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_stable() {
        assert_eq!(version(), "taquilla 0.1");
    }
}
