//! What keeps the talk secret from the meeting point, which passes it on.
//!
//! Two things are made of the [`Code`]: the name of the room, which the meeting point gets,
//! and a key that it never sees. With that key and a fresh pair for each connection, host and
//! guest agree on keys of their own ([`Greeting`]). So neither the meeting point nor another
//! guest can read along or speak for somebody.
//!
//! Only what browsers bring along is used, since the page has to do the same: PBKDF2, HKDF,
//! ECDH with P-256, and AES-256-GCM. `web/page/js/secret.js` is the other half, and a test on
//! each side has the same example.

use std::fmt;
use std::num::NonZeroU32;

use aws_lc_rs::{hkdf, pbkdf2, rand};
use onyx_talk::{Code, Pass};

pub(crate) use self::greeting::{Greeting, Side};
pub(crate) use self::seal::{Opener, Sealer};

mod greeting;
mod seal;

/// So often a code is mixed. Trying all codes is hopeless anyway with 60 bits. This makes it
/// hopeless also for a computer that does nothing else.
const ROUNDS: NonZeroU32 = NonZeroU32::new(600_000).expect("more than none");
/// The same for all, since a code is random and never used twice.
const SALT: &[u8] = b"onyx talk version 1";

/// What host and guest make of the code.
#[derive(Clone)]
pub(crate) struct Keys {
    room: String,
    door: [u8; 32],
}

impl Keys {
    /// Takes a noticeable part of a second, so not on the thread of the interface.
    pub(crate) fn of(code: &Code) -> Self {
        let mut mixed = [0; 32];
        let letters = code.letters().as_bytes();
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            ROUNDS,
            SALT,
            letters,
            &mut mixed,
        );
        let mixed = hkdf::Salt::new(hkdf::HKDF_SHA256, &[]).extract(&mixed);
        let room = expand::<16>(&mixed, b"room");
        let door = expand(&mixed, b"door");
        Self {
            room: hex(&room),
            door,
        }
    }

    /// Under which name the meeting point knows the talk.
    pub(crate) fn room(&self) -> &str {
        &self.room
    }
}

/// Without the key, so that it is in no log.
impl fmt::Debug for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Keys")
    }
}

/// How many bytes are wanted.
struct Length(usize);

impl hkdf::KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

fn expand<const N: usize>(from: &hkdf::Prk, purpose: &[u8]) -> [u8; N] {
    let mut out = [0; N];
    let purpose = [purpose];
    let expanded = from
        .expand(&purpose, Length(N))
        .and_then(|it| it.fill(&mut out));
    expanded.expect("32 bytes are far below the limit");
    out
}

/// Bytes that nobody can guess.
pub(crate) fn random<const N: usize>() -> [u8; N] {
    let mut out = [0; N];
    rand::fill(&mut out).expect("the system has random numbers");
    out
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    bytes.iter().fold(String::new(), |mut all, it| {
        let _ = write!(all, "{it:02x}");
        all
    })
}

/// A code for a new talk.
#[must_use]
pub fn new_code() -> Code {
    Code::new(random())
}

/// A pass for a guest who is let in.
#[must_use]
pub fn new_pass() -> Pass {
    Pass::new(random())
}

/// With which the host proves to the meeting point that it is the same as before.
pub(crate) fn new_proof() -> String {
    hex(&random::<32>())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers come from the browser's own functions, so the two sides cannot drift apart.
    #[test]
    fn the_page_makes_the_same_of_a_code() {
        let keys = Keys::of(&Code::parse("7K4M-Q2XP-9TRD").unwrap());
        assert_eq!(keys.room(), "f55059d03f51cd6d6a2412a3fabd38d4");
        assert_eq!(keys.door[..4], [0, 239, 213, 66]);
    }

    #[test]
    fn codes_and_proofs_differ() {
        assert_ne!(new_code(), new_code());
        assert_ne!(new_proof(), new_proof());
    }
}
