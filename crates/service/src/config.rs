//! Settings from environment variables, read into a `struct` and checked
//! at start-up: a service with a missing or wrong setting must not start.
//!
//! ```
//! use serde::Deserialize;
//! use taquilla_service::config::{self, Secret};
//!
//! #[derive(Debug, Deserialize)]
//! struct Config {
//!     database_url: Secret,
//!     #[serde(default = "default_addr")]
//!     addr: String,
//! }
//! fn default_addr() -> String { "0.0.0.0:3000".into() }
//!
//! let env = [("DATABASE_URL".to_owned(), "postgres://u:pw@db/x".to_owned())];
//! let config: Config = config::from_iter(env).unwrap();
//! assert_eq!(config.addr, "0.0.0.0:3000");
//! assert!(!format!("{config:?}").contains("pw"), "the secret is hidden");
//!
//! let error = config::from_iter::<Config>([]).unwrap_err();
//! assert_eq!(error.to_string(), "missing environment variable DATABASE_URL");
//! ```

use serde::{Deserialize, Deserializer};
use thiserror::Error;

/// A setting that must never be printed: a password, a connection string
/// with credentials, a signing key. `Debug` shows `"***"`, so logging the
/// whole configuration at start-up is safe.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    /// The value, for the one place that needs it. Calling `expose` makes
    /// every use of the secret easy to find.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("\"***\"")
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self)
    }
}

impl From<&str> for Secret {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

/// Why the configuration could not be read.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// A required variable is not set.
    #[error("missing environment variable {0}")]
    Missing(String),
    /// A variable has a value of the wrong type.
    #[error("invalid configuration: {0}")]
    Invalid(String),
}

/// Reads `T` from the process environment. Field `database_url` is read from
/// `DATABASE_URL`, and so on.
///
/// # Errors
/// [`ConfigError`] naming the variable that is missing or invalid.
pub fn from_env<T: for<'de> Deserialize<'de>>() -> Result<T, ConfigError> {
    from_iter(std::env::vars())
}

/// Like [`from_env`], from any list of variables (for tests).
///
/// # Errors
/// [`ConfigError`] naming the variable that is missing or invalid.
pub fn from_iter<T: for<'de> Deserialize<'de>>(
    vars: impl IntoIterator<Item = (String, String)>,
) -> Result<T, ConfigError> {
    // An empty value (`DATABASE_URL=`) is a mistake, not a setting: it
    // counts as missing, so the service fails at start and says which one.
    let vars = vars.into_iter().filter(|(_, value)| !value.is_empty());
    envy::from_iter(vars).map_err(|error| match error {
        envy::Error::MissingValue(name) => ConfigError::Missing(name.to_uppercase()),
        envy::Error::Custom(message) => ConfigError::Invalid(message),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    struct Sample {
        database_url: Secret,
        #[serde(default)]
        timeout_ms: u64,
    }

    fn vars(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn an_empty_value_counts_as_missing() {
        let error = from_iter::<Sample>(vars(&[("DATABASE_URL", "")])).unwrap_err();
        assert_eq!(error, ConfigError::Missing("DATABASE_URL".into()));
    }

    #[test]
    fn a_value_of_the_wrong_type_is_invalid() {
        let error = from_iter::<Sample>(vars(&[("DATABASE_URL", "x"), ("TIMEOUT_MS", "soon")]))
            .unwrap_err();
        assert!(matches!(error, ConfigError::Invalid(message) if message.contains("soon")));
    }

    #[test]
    fn the_secret_is_readable_but_not_printable() {
        let sample =
            from_iter::<Sample>(vars(&[("DATABASE_URL", "postgres://u:pw@db/x")])).unwrap();
        assert_eq!(sample.database_url.expose(), "postgres://u:pw@db/x");
        assert_eq!(sample.timeout_ms, 0);
        assert!(!format!("{sample:?}").contains("pw"));
    }
}
