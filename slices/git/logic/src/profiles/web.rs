//! Loads small answers from the web, as bytes.

use std::io::{Read as _, Seek as _};
use std::sync::Arc;

use onyx_jobs::{Control, State};
use onyx_platform::web::{self, Limits, LoadError, Patience, Redirection};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

/// Loads an address. Tests have one of their own.
pub(super) type Load = Arc<dyn Fn(&str, &Control) -> Result<Vec<u8>, Miss> + Send + Sync>;

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Miss {
    /// The site does not know it, or does not tell.
    Refused,
    /// Nobody answered. Another time it may be better.
    Unreachable,
}

/// A page with a hundred commits is below that, and so is every small picture.
const LIMITS: Limits = Limits {
    most: 2 * 1024 * 1024,
    patience: Patience::Seconds(20),
    redirection: Redirection::AsSafe,
};

/// curl ends with this if the server answers with an error.
const REFUSED: i32 = 22;

pub(super) fn load(address: &str, control: &Control) -> Result<Vec<u8>, Miss> {
    let answer = || -> Result<Vec<u8>, LoadError> {
        let mut file = tempfile::tempfile()?;
        let goes_on = |_| control.state() != State::Cancelled;
        web::load(address, LIMITS, &file, goes_on)?;
        file.rewind()?;
        let mut bytes = Vec::new();
        file.take(LIMITS.most).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    // The address can have that of a person in it, so it is not logged.
    answer().map_err(|error| match error {
        LoadError::NoAnswer(status) if status.code() == Some(REFUSED) => Miss::Refused,
        LoadError::TooLarge => Miss::Refused,
        LoadError::NoAnswer(_) | LoadError::NoCurl | LoadError::Stopped | LoadError::Disk(_) => {
            log::debug!("could not ask for a profile: {error}");
            Miss::Unreachable
        }
    })
}

/// Text as part of an address.
pub(super) fn encoded(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}

/// `None` if the site refuses, since the rest may be known all the same.
pub(super) fn optional<T>(answer: Result<T, Miss>) -> Result<Option<T>, Miss> {
    match answer {
        Ok(answer) => Ok(Some(answer)),
        Err(Miss::Refused) => Ok(None),
        Err(Miss::Unreachable) => Err(Miss::Unreachable),
    }
}
