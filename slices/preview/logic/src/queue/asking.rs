//! Asks a helper, and says in our words what became of it.

use std::fs::File;
use std::time::Duration;

use onyx_platform::confined::{AskError, Confined, Patience, Reply};

use super::{Answer, PreviewError};
use crate::picture::{Side, Unreadable};
use crate::wire::{self, Request};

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
    let patience = Patience { time, given_up };
    let reply = send(file, &Request::picture(side), patience, helper)?;
    Ok(wire::parse_reply(reply, side)?)
}

/// Asks for anything.
pub(crate) fn send(
    file: &File,
    request: &Request,
    patience: Patience<'_>,
    helper: &mut Confined,
) -> Result<Reply, PreviewError> {
    match helper.ask(file, &request.to_bytes(), patience) {
        Ok(reply) => Ok(reply),
        Err(AskError::NotStarted(error)) => {
            log::warn!("no helper for previews: {error}");
            Err(PreviewError::NoHelper(error))
        }
        Err(AskError::Died) => Err(Unreadable::Harmful.into()),
        Err(AskError::Late | AskError::GivenUp) => Err(Unreadable::TooSlow.into()),
    }
}
