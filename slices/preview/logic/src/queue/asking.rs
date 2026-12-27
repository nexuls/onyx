//! Asks a helper for one picture, and says in our words what became of it.

use std::fs::File;
use std::time::Duration;

use onyx_platform::confined::{AskError, Confined, Patience};

use super::{Answer, PreviewError};
use crate::picture::{Side, Unreadable};
use crate::wire;

/// What a helper shall do.
#[derive(Clone, Copy)]
pub(super) struct Asked<'a> {
    pub(super) file: &'a File,
    pub(super) side: Side,
    /// The helper is ended after this.
    pub(super) time: Duration,
}

pub(super) fn ask(asked: Asked<'_>, given_up: &dyn Fn() -> bool, helper: &mut Confined) -> Answer {
    let Asked { file, side, time } = asked;
    match helper.ask(file, &wire::request(side), Patience { time, given_up }) {
        Ok(reply) => Ok(wire::parse_reply(reply, side)?),
        Err(AskError::NotStarted(error)) => {
            log::warn!("no helper for previews: {error}");
            Err(PreviewError::NoHelper(error))
        }
        Err(AskError::Died) => Err(Unreadable::Harmful.into()),
        Err(AskError::Late | AskError::GivenUp) => Err(Unreadable::TooSlow.into()),
    }
}
