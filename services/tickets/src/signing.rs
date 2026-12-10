//! Ticket codes that cannot be forged: the ticket id plus an HMAC-SHA256
//! signature made with a key only the tickets service knows.
//!
//! The code in the QR is `<ticket id>.<key id>.<signature in hex>`. The key
//! id lets several keys be valid at once, so a key can be rotated without
//! invalidating the tickets already sold: new tickets use the first key, and
//! old ones are still checked against theirs.

use std::collections::HashMap;

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use thiserror::Error;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

/// Shortest accepted key: 256 bits, the output size of SHA-256.
pub const MIN_KEY_BYTES: usize = 32;

/// Why a code was refused. Deliberately vague towards the client: telling
/// an attacker *which* part was wrong would help them.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum InvalidCode {
    /// Not `<uuid>.<key>.<hex>`.
    #[error("malformed ticket code")]
    Malformed,
    /// Signed with a key this service does not have (any more).
    #[error("unknown signing key")]
    UnknownKey,
    /// The signature does not match: forged or altered.
    #[error("bad signature")]
    BadSignature,
}

/// Why a key set could not be built.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum KeyError {
    /// No key at all.
    #[error("no signing key")]
    Empty,
    /// An entry is not `<id>:<hex>`, or its hex is invalid.
    #[error("signing key {0:?} is not `<id>:<hex>`")]
    Malformed(String),
    /// A key is shorter than [`MIN_KEY_BYTES`].
    #[error("signing key {0:?} is shorter than {MIN_KEY_BYTES} bytes")]
    TooShort(String),
}

/// The signing keys. The first one signs; all of them verify.
#[derive(Clone)]
pub struct SigningKeys {
    active: String,
    keys: HashMap<String, Vec<u8>>,
}

/// Never print a secret, not even in a debug log: only the key ids.
impl std::fmt::Debug for SigningKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut ids: Vec<&String> = self.keys.keys().collect();
        ids.sort();
        f.debug_struct("SigningKeys")
            .field("active", &self.active)
            .field("ids", &ids)
            .finish_non_exhaustive()
    }
}

impl SigningKeys {
    /// Parses `id:hex,id:hex,...`, the format of `TICKETS_KEYS`. The first
    /// key is the active one.
    ///
    /// # Errors
    /// [`KeyError`] if the list is empty, an entry is malformed or a key is
    /// too short.
    pub fn parse(spec: &str) -> Result<Self, KeyError> {
        let mut active = None;
        let mut keys = HashMap::new();
        for entry in spec
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
        {
            let (id, secret) = entry
                .split_once(':')
                .ok_or_else(|| KeyError::Malformed(entry.into()))?;
            if id.is_empty() || id.contains('.') {
                return Err(KeyError::Malformed(id.into()));
            }
            let secret = hex::decode(secret).map_err(|_| KeyError::Malformed(id.into()))?;
            if secret.len() < MIN_KEY_BYTES {
                return Err(KeyError::TooShort(id.into()));
            }
            active.get_or_insert_with(|| id.to_owned());
            keys.insert(id.to_owned(), secret);
        }
        Ok(Self {
            active: active.ok_or(KeyError::Empty)?,
            keys,
        })
    }

    /// The code to print in the QR of `ticket`.
    #[must_use]
    pub fn sign(&self, ticket: Uuid) -> String {
        let signature = mac(&self.keys[&self.active], ticket)
            .finalize()
            .into_bytes();
        format!("{ticket}.{}.{}", self.active, hex::encode(signature))
    }

    /// The ticket a code belongs to, if the code is genuine.
    ///
    /// # Errors
    /// [`InvalidCode`] if it is malformed, signed with an unknown key or
    /// forged.
    pub fn verify(&self, code: &str) -> Result<Uuid, InvalidCode> {
        let mut parts = code.trim().splitn(3, '.');
        let (Some(ticket), Some(key), Some(signature)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(InvalidCode::Malformed);
        };
        let ticket: Uuid = ticket.parse().map_err(|_| InvalidCode::Malformed)?;
        let signature = hex::decode(signature).map_err(|_| InvalidCode::Malformed)?;
        let secret = self.keys.get(key).ok_or(InvalidCode::UnknownKey)?;
        // `verify_slice` compares in **constant time**. `==` on the bytes
        // would stop at the first different byte, and by timing many tries
        // an attacker could find the right signature byte by byte.
        mac(secret, ticket)
            .verify_slice(&signature)
            .map_err(|_| InvalidCode::BadSignature)?;
        Ok(ticket)
    }
}

fn mac(secret: &[u8], ticket: Uuid) -> HmacSha256 {
    // HMAC accepts keys of any length, so this cannot fail; `parse` already
    // made sure the keys are long enough to be safe.
    let mut mac = HmacSha256::new_from_slice(secret).unwrap_or_else(|_| unreachable!());
    mac.update(ticket.as_bytes());
    mac
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "k1:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const NEW: &str = "k2:ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221100";

    fn ticket() -> Uuid {
        Uuid::from_u128(42)
    }

    #[test]
    fn a_signed_code_verifies() {
        let keys = SigningKeys::parse(OLD).unwrap();
        let code = keys.sign(ticket());
        assert!(code.starts_with("00000000-0000-0000-0000-00000000002a.k1."));
        assert_eq!(keys.verify(&code), Ok(ticket()));
    }

    #[test]
    fn a_forged_or_altered_code_is_refused() {
        let keys = SigningKeys::parse(OLD).unwrap();
        let code = keys.sign(ticket());
        // Same signature, another ticket.
        let other = code.replace("2a.k1", "2b.k1");
        assert_eq!(keys.verify(&other), Err(InvalidCode::BadSignature));
        // One signature digit changed.
        let mut altered = code.clone();
        let last = altered.pop().unwrap();
        altered.push(if last == '0' { '1' } else { '0' });
        assert_eq!(keys.verify(&altered), Err(InvalidCode::BadSignature));
        assert_eq!(keys.verify("not a code"), Err(InvalidCode::Malformed));
        assert_eq!(
            keys.verify(&code.replace(".k1.", ".k9.")),
            Err(InvalidCode::UnknownKey)
        );
    }

    #[test]
    fn rotation_keeps_old_tickets_valid() {
        let before = SigningKeys::parse(OLD).unwrap();
        let old_code = before.sign(ticket());
        let after = SigningKeys::parse(&format!("{NEW},{OLD}")).unwrap();
        assert!(
            after.sign(ticket()).contains(".k2."),
            "new tickets use the new key"
        );
        assert_eq!(after.verify(&old_code), Ok(ticket()));
    }

    #[test]
    fn weak_or_malformed_keys_are_refused() {
        assert_eq!(SigningKeys::parse("").unwrap_err(), KeyError::Empty);
        assert_eq!(
            SigningKeys::parse("short:00ff").unwrap_err(),
            KeyError::TooShort("short".into())
        );
        assert!(matches!(
            SigningKeys::parse("nocolon").unwrap_err(),
            KeyError::Malformed(_)
        ));
    }

    #[test]
    fn debug_output_hides_the_secrets() {
        let keys = SigningKeys::parse(OLD).unwrap();
        let printed = format!("{keys:?}");
        assert!(printed.contains("k1"));
        assert!(!printed.contains("0001020304"), "{printed}");
    }
}
