//! [`Pass`]: lets a guest who was admitted come back after losing the connection.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Known only to the host and to one guest. It has to be made of random bytes.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Pass([u8; 16]);

impl Pass {
    /// Makes one of bytes that nobody can guess.
    #[must_use]
    pub const fn new(random: [u8; 16]) -> Self {
        Self(random)
    }
}

/// Without the bytes, so that they are in no log.
impl fmt::Debug for Pass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Pass")
    }
}
