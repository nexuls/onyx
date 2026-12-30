//! Loads files with the installed `curl`, as pictures of texts are
//! ([0016](../../../../.agents/decisions/0016-curl.md)). It gets nothing of the user, and
//! what it brings is not trusted.

use std::fs::File;
use std::io::{Read as _, Seek as _};

use onyx_platform::web::{self, Limits, LoadError, Patience, Redirection};

use crate::Trouble;

/// Loads something short. Blocks.
pub(crate) fn text(address: &str, most: u64) -> Result<Vec<u8>, Trouble> {
    let mut file = tempfile::tempfile()?;
    load(address, most, &file, |_| true)?;
    file.rewind()?;
    let mut content = Vec::new();
    file.read_to_end(&mut content)?;
    Ok(content)
}

/// Loads into a file. `goes_on` hears how many bytes are there, and can end it. Blocks.
pub(crate) fn load(
    address: &str,
    most: u64,
    file: &File,
    goes_on: impl FnMut(u64) -> bool,
) -> Result<(), Trouble> {
    let limits = Limits {
        most,
        // A slow connection may take its time, but not one that stands still.
        patience: Patience::WhileItMoves,
        redirection: Redirection::AsSafe,
    };
    web::load(address, limits, file, goes_on).map_err(|error| match error {
        LoadError::NoCurl => Trouble::NoCurl,
        LoadError::TooLarge => Trouble::NoSense,
        LoadError::Stopped => Trouble::Stopped,
        LoadError::NoAnswer(status) => {
            log::info!("curl ended with {status} for {address}");
            Trouble::NoAnswer
        }
        LoadError::Disk(error) => Trouble::Disk(error),
    })
}
