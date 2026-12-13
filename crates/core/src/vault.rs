//! 私人保险箱 (Private Box): a fence whose contents are hidden until its password is typed.
//!
//! Only a salted, iterated SHA-256 hash of the password is kept, in `config.json`; the password
//! itself is never stored and nothing leaves the computer. This is a screen lock for a fence,
//! not disk encryption: the files behind it are where they were, in the folders the fence
//! shows. The iteration count makes a guessed password cost as much as it should.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The iterations a new password is hashed with. A file keeps the count it was written with,
/// so raising this never locks anyone out.
pub const ITERATIONS: u32 = 120_000;
/// Below this a hand-edited file could make a hash that is cheap to break; such a file is
/// still read (the password would simply not match a guess) but never written by us.
pub const MIN_ITERATIONS: u32 = 10_000;

/// What `config.json` keeps of a fence's password: its salt, the hash and the state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct PrivateBox {
    /// Hex of the random salt the hash was made with.
    pub salt: String,
    /// Hex of the iterated SHA-256 of `salt` and the password.
    pub hash: String,
    #[serde(default = "default_iterations")]
    pub iterations: u32,
    /// The fence showed nothing of its contents at the last save.
    #[serde(default)]
    pub locked: bool,
}

fn default_iterations() -> u32 {
    ITERATIONS
}

impl PrivateBox {
    /// A new password, hashed with a fresh random salt.
    pub fn new(password: &str) -> Self {
        let salt = uuid::Uuid::new_v4();
        let salt_hex = hex(salt.as_bytes());
        Self {
            hash: hash_password(password, &salt_hex, ITERATIONS),
            salt: salt_hex,
            iterations: ITERATIONS,
            locked: true,
        }
    }

    /// Whether `password` is the one this box was made with.
    pub fn verify(&self, password: &str) -> bool {
        let iterations = self.iterations.max(MIN_ITERATIONS);
        let made = hash_password(password, &self.salt, iterations);
        constant_time_eq(made.as_bytes(), self.hash.as_bytes())
    }

    /// Replaces the password, keeping the box's lock state.
    pub fn set_password(&mut self, password: &str) {
        let locked = self.locked;
        *self = Self::new(password);
        self.locked = locked;
    }
}

/// 20 bytes of a password's salted SHA-256, repeated `iterations` times, as hex.
///
/// The salt is hex text, so a hand-written `salt` cannot smuggle separators into the digest.
fn hash_password(password: &str, salt_hex: &str, iterations: u32) -> String {
    let mut digest = Sha256::new();
    digest.update(salt_hex.as_bytes());
    digest.update([0u8]);
    digest.update(password.as_bytes());
    let mut block = digest.finalize();
    let mut n = iterations.max(1);
    while n > 1 {
        let mut again = Sha256::new();
        again.update(block);
        again.update(salt_hex.as_bytes());
        block = again.finalize();
        n -= 1;
    }
    hex(&block)
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Compares without stopping at the first different byte, so the time taken says no more than
/// a byte or two about where a guess was wrong.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_is_not_kept_and_only_it_verifies() {
        let box_ = PrivateBox::new("correct horse");
        assert!(!box_.hash.contains("correct"));
        assert_eq!(box_.hash.len(), 64);
        assert_eq!(box_.salt.len(), 32);
        assert!(box_.verify("correct horse"));
        assert!(!box_.verify("correct hors"));
        assert!(!box_.verify(""));
        assert!(box_.locked);
    }

    #[test]
    fn two_boxes_with_one_password_differ() {
        let a = PrivateBox::new("same");
        let b = PrivateBox::new("same");
        assert_ne!(a.salt, b.salt);
        assert_ne!(a.hash, b.hash);
        assert!(a.verify("same") && b.verify("same"));
    }

    #[test]
    fn a_new_password_replaces_the_old_one_and_keeps_the_lock_state() {
        let mut b = PrivateBox::new("old");
        b.locked = false;
        b.set_password("new");
        assert!(!b.locked);
        assert!(!b.verify("old"));
        assert!(b.verify("new"));
    }

    #[test]
    fn a_box_with_a_hand_written_iteration_count_still_reads() {
        let b: PrivateBox =
            serde_json::from_str(r#"{"salt":"ab","hash":"cd","iterations":1,"locked":true}"#)
                .unwrap();
        assert_eq!(b.iterations, 1);
        assert!(!b.verify("anything"));
        // The count is in the file, so a hash made with the old count still verifies.
        let first = PrivateBox::new("x");
        let old = PrivateBox {
            hash: hash_password("x", &first.salt, MIN_ITERATIONS),
            iterations: MIN_ITERATIONS,
            ..first
        };
        assert!(old.verify("x"));
    }
}
