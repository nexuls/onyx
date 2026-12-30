//! [`fetch`]: reads a picture from the web, after the user has asked for it.
//!
//! What it brings is not trusted: only a helper looks into it
//! ([0016](../../../../.agents/decisions/0016-curl.md)).

use std::fs::File;
use std::io::{self, Seek as _};

use onyx_platform::web::{Limits, LoadError, Patience, Redirection, load};

/// Larger ones are no pictures for a text, and after this time nobody waits any more.
const LIMITS: Limits = Limits {
    most: 32 << 20,
    patience: Patience::Seconds(20),
    redirection: Redirection::Anywhere,
};

/// Brings the content into a file without a name, which is gone once it is closed. Blocks.
pub(crate) fn fetch(address: &str, given_up: impl Fn() -> bool) -> io::Result<File> {
    let mut file = tempfile::tempfile()?;
    load(address, LIMITS, &file, |_| !given_up()).map_err(|error| match error {
        LoadError::Disk(error) => error,
        LoadError::Stopped | LoadError::TooLarge => io::ErrorKind::Interrupted.into(),
        LoadError::NoCurl | LoadError::NoAnswer(_) => io::Error::other(error),
    })?;
    file.rewind()?;
    Ok(file)
}
