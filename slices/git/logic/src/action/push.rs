//! [`Target`]: where a branch is pushed to.
//!
//! It is always written out. Without that, settings decide what is pushed, and they can
//! name other branches or force the push.

use std::process::Command;

use onyx_jobs::Control;

use super::ActionError;
use crate::os_bytes::os_string;
use crate::{BranchName, Head, Read, Repository};

/// A branch and its place on a server.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Target {
    server: Vec<u8>,
    branch: BranchName,
    /// It was never there, and will be followed from now on.
    new: bool,
}

const HEADS: &[u8] = b"refs/heads/";

impl Target {
    /// Finds it for the branch that is checked out. Blocks.
    pub(super) fn find(repository: &Repository, control: &Control) -> Result<Self, ActionError> {
        let Head::Branch { name, .. } = repository.status(control)?.head else {
            return Err(ActionError::NoBranch);
        };
        let answer = repository.read(&Read::PushTarget(name.clone()), control)?;
        let answer = answer.strip_suffix(b"\n").unwrap_or(&answer);
        let mut fields = answer.split(|byte| *byte == 0);
        // Empty for a branch without a commit.
        let mut field = || fields.next().unwrap_or_default().to_vec();
        let (followed, place, server) = (field(), field(), field());
        // A dot stands for this repository.
        if place.is_empty() || followed == b"." {
            let server = if server.is_empty() || server == b"." {
                only_server(repository, control)?
            } else {
                server
            };
            return Ok(Self {
                server,
                branch: name,
                new: true,
            });
        }
        // Some push to a copy of their own, where the branch has its own name.
        if server.is_empty() || server == followed {
            let there = place.strip_prefix(HEADS).unwrap_or(&place);
            if there != name.as_bytes() {
                let upstream = [&followed[..], b"/", there].concat();
                return Err(ActionError::OtherName {
                    branch: name.to_string(),
                    upstream: String::from_utf8_lossy(&upstream).into_owned(),
                });
            }
        }
        Ok(Self {
            server: if server.is_empty() { followed } else { server },
            branch: name,
            new: false,
        })
    }

    pub(super) fn add_to(&self, command: &mut Command) {
        if self.new {
            command.arg("--set-upstream");
        }
        command.arg("--");
        // Both came from git, so that they can be written again.
        let name = self.branch.as_bytes();
        let from_to = [HEADS, name, b":", HEADS, name].concat();
        for argument in [&self.server, &from_to] {
            command.args(os_string(argument));
        }
    }
}

/// The server that git would take, too: the only one, or `origin`.
fn only_server(repository: &Repository, control: &Control) -> Result<Vec<u8>, ActionError> {
    let answer = repository.read(&Read::Servers, control)?;
    let servers = answer.split(|byte| *byte == b'\n');
    let servers: Vec<_> = servers.filter(|server| !server.is_empty()).collect();
    match &servers[..] {
        [only] => Ok(only.to_vec()),
        several if several.contains(&&b"origin"[..]) => Ok(b"origin".to_vec()),
        _ => Err(ActionError::NoServer),
    }
}
