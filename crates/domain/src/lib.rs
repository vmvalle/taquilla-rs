//! Taquilla domain: pure types and business rules, without I/O.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_stable() {
        assert_eq!(version(), "taquilla 0.1");
    }
}
