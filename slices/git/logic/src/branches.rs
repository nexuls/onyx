//! [`Branches`]: every name for a commit, to choose what to work on.

use std::time::SystemTime;

use onyx_jobs::Control;

use crate::aside::aside;
use crate::history::parse_time;
use crate::{BranchName, CommitId, GitError, Read, Repository};

/// Everything that can be checked out, each kind with the newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Branches {
    /// The branches here.
    pub local: Vec<Branch>,
    /// Those of servers that no branch here follows.
    pub remote: Vec<RemoteBranch>,
    /// The tags.
    pub tags: Vec<Tag>,
}

/// A branch of this repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    /// Its name.
    pub name: BranchName,
    /// Its last commit.
    pub tip: CommitId,
    /// When that was made.
    pub time: SystemTime,
    /// The branch that it is compared with, such as `origin/main`.
    pub upstream: Option<BranchName>,
    /// Whether somebody works on it.
    pub place: Place,
}

/// Where a branch is checked out. Git allows that only once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Nowhere.
    Free,
    /// In this folder.
    Here,
    /// In another folder of the same repository.
    Elsewhere,
}

/// A branch as it was on a server when that was last asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteBranch {
    /// With the server, such as `origin/main`.
    pub whole: BranchName,
    /// Without it. A branch here would get this name.
    pub name: BranchName,
    /// When its last commit was made.
    pub time: SystemTime,
}

/// A name that stays where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    /// Follows the same rules as that of a branch.
    pub name: BranchName,
    /// When it was made, or its commit.
    pub time: SystemTime,
}

/// So many fields git writes for each name.
const FIELDS: usize = 7;

impl Branches {
    /// Reads them. `done` is called on another thread.
    pub fn read(
        repository: Repository,
        done: impl FnOnce(Result<Self, GitError>) + Send + 'static,
    ) {
        aside("git branches", move || {
            done(repository.branches(&Control::default()));
        });
    }

    fn parse(names: &[u8], servers: &[u8]) -> Result<Self, GitError> {
        let servers: Vec<_> = servers
            .split(|byte| *byte == b'\n')
            .filter(|server| !server.is_empty())
            .collect();
        let mut branches = Self::default();
        let fields: Vec<_> = names.split(|byte| *byte == 0).collect();
        let (records, rest) = fields.as_chunks::<FIELDS>();
        // After the last record there is only the end of its line.
        if !matches!(rest, [end] if end.trim_ascii().is_empty()) {
            return Err(GitError::Misunderstood);
        }
        for record in records {
            branches.take(record, &servers)?;
        }
        let followed = |remote: &RemoteBranch| {
            let mut upstreams = branches
                .local
                .iter()
                .filter_map(|one| one.upstream.as_ref());
            upstreams.any(|upstream| *upstream == remote.whole)
        };
        branches.remote = branches
            .remote
            .iter()
            .filter(|remote| !followed(remote))
            .cloned()
            .collect();
        Ok(branches)
    }

    fn take(&mut self, record: &[&[u8]; FIELDS], servers: &[&[u8]]) -> Result<(), GitError> {
        let [name, leads_to, tip, time, upstream, here, folder] = *record;
        // Each record begins on a new line.
        let name = name.strip_prefix(b"\n").unwrap_or(name);
        // `origin/HEAD` only says which branch the server prefers.
        if !leads_to.is_empty() {
            return Ok(());
        }
        let time = parse_time(time).ok_or(GitError::Misunderstood)?;
        // Tools can write names that git itself refuses. Those cannot be offered.
        if let Some(name) = name.strip_prefix(b"refs/heads/") {
            let Ok(name) = BranchName::parse(name) else {
                return Ok(());
            };
            let upstream = upstream.strip_prefix(b"refs/remotes/");
            self.local.push(Branch {
                name,
                tip: CommitId::parse(tip).map_err(|_| GitError::Misunderstood)?,
                time,
                upstream: upstream.and_then(|name| BranchName::parse(name).ok()),
                place: match (here, folder) {
                    (b"*", _) => Place::Here,
                    (_, b"") => Place::Free,
                    _ => Place::Elsewhere,
                },
            });
        } else if let Some(whole) = name.strip_prefix(b"refs/remotes/") {
            let name = without_server(whole, servers);
            if let (Ok(whole), Ok(name)) = (BranchName::parse(whole), BranchName::parse(name)) {
                self.remote.push(RemoteBranch { whole, name, time });
            }
        } else if let Some(name) = name.strip_prefix(b"refs/tags/") {
            let name = BranchName::parse(name).ok();
            self.tags.extend(name.map(|name| Tag { name, time }));
        }
        Ok(())
    }
}

/// The name of a server can have a slash too.
fn without_server<'a>(whole: &'a [u8], servers: &[&[u8]]) -> &'a [u8] {
    let rest = |server: &&[u8]| whole.strip_prefix(*server)?.strip_prefix(b"/");
    let known = servers.iter().find_map(rest);
    known.unwrap_or_else(|| {
        // The server is not known any more.
        let slash = whole.iter().position(|byte| *byte == b'/');
        slash.map_or(whole, |slash| &whole[slash + 1..])
    })
}

impl Repository {
    /// Every branch and tag. Blocks.
    ///
    /// # Errors
    ///
    /// As for [`status`](Self::status).
    pub fn branches(&self, control: &Control) -> Result<Branches, GitError> {
        let names = self.read(&Read::Branches, control)?;
        Branches::parse(&names, &self.read(&Read::Servers, control)?)
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use onyx_testkit::Repo;

    use super::*;
    use crate::Git;

    fn branches(repo: &Repo) -> Branches {
        let git = Git::find().unwrap().with_users_settings(repo.settings());
        let control = Control::default();
        let repository = Repository::around(&repo.path(), &git, &control);
        repository.unwrap().unwrap().branches(&control).unwrap()
    }

    fn names<T>(all: &[T], name: impl Fn(&T) -> String) -> Vec<String> {
        all.iter().map(name).collect()
    }

    #[test]
    fn every_kind_is_told_apart() {
        let repo = Repo::new();
        assert_eq!(branches(&repo), Branches::default());
        repo.commit("First");
        for branch in ["feat/a", "used", "caf\u{e9}"] {
            repo.git(&["branch", branch]);
        }
        repo.git(&["tag", "v1"]);
        repo.git(&["tag", "-a", "v2", "-m", "Two"]);
        for server in ["our", "my/own"] {
            repo.git(&["remote", "add", server, "nowhere"]);
        }
        for remote in ["our/main", "our/feat/b", "my/own/c", "old/d"] {
            repo.git(&["update-ref", &format!("refs/remotes/{remote}"), "HEAD"]);
        }
        repo.git(&[
            "symbolic-ref",
            "refs/remotes/our/HEAD",
            "refs/remotes/our/main",
        ]);
        repo.git(&["branch", "--set-upstream-to=our/main"]);
        repo.git(&["worktree", "add", "--quiet", "else\nwhere", "used"]);

        let found = branches(&repo);
        let local = names(&found.local, |branch| {
            format!("{} {:?}", branch.name, branch.place)
        });
        let wanted = ["café Free", "feat/a Free", "main Here", "used Elsewhere"];
        assert_eq!(local, wanted);
        let main = found.local.iter().find(|one| one.place == Place::Here);
        let upstream = main.unwrap().upstream.clone().unwrap();
        assert_eq!(upstream.to_string(), "our/main");
        // The one that is followed already is left out.
        let remote = names(&found.remote, |one| format!("{} {}", one.whole, one.name));
        assert_eq!(remote, ["my/own/c c", "old/d d", "our/feat/b feat/b"]);
        assert_eq!(names(&found.tags, |tag| tag.name.to_string()), ["v1", "v2"]);
    }

    #[test]
    fn half_an_answer_is_refused() {
        assert!(Branches::parse(b"refs/heads/a\0\0", b"").is_err());
        assert!(Branches::parse(b"", b"").is_ok());
    }
}
