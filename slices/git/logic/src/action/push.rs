//! Finds out where a branch is pushed to, and understands why a server refuses it.
//!
//! The place is always written out. Without that, settings decide what is pushed, and they
//! can name other branches or force the push.

use std::process::Command;

use onyx_jobs::Control;

use super::ActionError;
use super::command::{NO_SUBMODULES, Step};
use crate::os_bytes::os_string;
use crate::{BranchName, GitError, Head, Read, Repository};

/// A branch and its place on a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    server: Vec<u8>,
    branch: BranchName,
}

/// A branch that no server has yet, and where it would go. Others may see it there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publication {
    target: Target,
    address: String,
}

impl Publication {
    /// The branch, which will have the same name there.
    #[must_use]
    pub const fn branch(&self) -> &BranchName {
        &self.target.branch
    }

    /// The name of the server, for people.
    #[must_use]
    pub fn server(&self) -> String {
        String::from_utf8_lossy(&self.target.server).into_owned()
    }

    /// Where the server is, for people. Without a name and password that may be in there.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    pub(super) fn step(&self, repository: &Repository) -> Step {
        push(repository, Some("--set-upstream"), &self.target)
    }
}

const HEADS: &[u8] = b"refs/heads/";

/// Pushes the branch that is checked out. Refused if it was never there, as the user has
/// not seen where it would go.
pub(super) fn step(repository: &Repository, control: &Control) -> Result<Step, ActionError> {
    let target = Target::find(repository, control)?;
    Ok(push(repository, None, &target))
}

fn push(repository: &Repository, how: Option<&'static str>, target: &Target) -> Step {
    let words = ["push", "--progress", NO_SUBMODULES].into_iter();
    let mut step = Step::new(repository, words.chain(how).chain(["--"]), Vec::new());
    target.add_to(&mut step.command);
    step
}

/// Tells a branch that is behind from other reasons to refuse it. Git does not translate
/// these lines.
pub(super) fn explain(error: ActionError) -> ActionError {
    let ActionError::Git(GitError::Failed { words }) = &error else {
        return error;
    };
    let refused = |why: &str| {
        let mut lines = words.lines().map(str::trim);
        lines.any(|line| line.starts_with("! [rejected]") && line.ends_with(why))
    };
    if refused("(fetch first)") {
        ActionError::FetchFirst
    } else if refused("(non-fast-forward)") {
        ActionError::PullFirst
    } else {
        error
    }
}

impl Target {
    /// Finds it for the branch that is checked out. Blocks.
    fn find(repository: &Repository, control: &Control) -> Result<Self, ActionError> {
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
            let address = address(repository, &server, control);
            return Err(ActionError::Unpublished(Publication {
                target: Self {
                    server,
                    branch: name,
                },
                address,
            }));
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
        })
    }

    fn add_to(&self, command: &mut Command) {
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

/// The address that belongs to the name of a server. Instead of a name there can be an
/// address in the first place.
fn address(repository: &Repository, server: &[u8], control: &Control) -> String {
    let name = os_string(server).unwrap_or_default();
    let answer = repository.read(&Read::AddressOf(name), control);
    let address = answer.unwrap_or_else(|_| server.to_vec());
    let address = String::from_utf8_lossy(&address);
    without_login(address.lines().next().unwrap_or_default())
}

/// Some keep a password or a token in the address.
fn without_login(address: &str) -> String {
    let parts = address.split_once("://").and_then(|(kind, rest)| {
        let end = rest.find('/').unwrap_or(rest.len());
        let (_, host) = rest[..end].rsplit_once('@')?;
        Some(format!("{kind}://{host}{}", &rest[end..]))
    });
    parts.unwrap_or_else(|| address.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_sees_a_password_in_an_address() {
        for (address, shown) in [
            ("https://me:secret@host/a@b.git", "https://host/a@b.git"),
            ("https://token@host", "https://host"),
            ("https://me:p@ss@host:80/a", "https://host:80/a"),
            ("https://host/a", "https://host/a"),
            ("git@host:a.git", "git@host:a.git"),
            ("/srv/a@b", "/srv/a@b"),
        ] {
            assert_eq!(without_login(address), shown);
        }
    }

    #[test]
    fn only_a_branch_that_is_behind_can_be_helped_by_fetching() {
        let explained = |line: &str| {
            let words = format!("To /srv/a\n {line}\nerror: failed to push some refs");
            explain(GitError::Failed { words }.into())
        };
        let refused = "! [rejected]        main -> main";
        let error = explained(&format!("{refused} (fetch first)"));
        assert!(matches!(error, ActionError::FetchFirst));
        let error = explained(&format!("{refused} (non-fast-forward)"));
        assert!(matches!(error, ActionError::PullFirst));
        let error = explained("! [remote rejected] main -> main (fetch first)");
        assert!(matches!(error, ActionError::Git(_)));
    }
}
