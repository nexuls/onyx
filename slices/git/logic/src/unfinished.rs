//! [`Unfinished`]: what git waits to be finished or given up.
//!
//! While a merge or a rebase is under way, the branch and the changed files are not
//! what they seem. Git has no command that tells in a format for programs, so this
//! looks at the files that `git status` looks at for its own words.

use std::fs::File;
use std::io::Read as _;

use onyx_core::AbsPath;

use crate::BranchName;

/// Work of git that was stopped half way, usually by a conflict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfinished {
    /// `git merge`.
    Merge,
    /// `git rebase`, of this branch. `None` if it started from a commit.
    Rebase(Option<BranchName>),
    /// `git cherry-pick`.
    CherryPick,
    /// `git revert`.
    Revert,
    /// `git am`, which applies patches from mails.
    Mail,
    /// `git bisect`, which looks for the commit that broke something.
    Bisect,
}

/// The name of a branch is shorter. More than that is not read.
const LONGEST: u64 = 4096;

impl Unfinished {
    /// Looks into the folder where git keeps the state of a worktree. Blocks for a
    /// moment.
    pub(crate) fn find(data: &AbsPath) -> Option<Self> {
        let has = |name: &str| data.as_path().join(name).symlink_metadata().is_ok();
        // The order matters: a rebase stops with the files of a cherry-pick as well.
        if has("rebase-merge") {
            Some(Self::Rebase(branch(data, "rebase-merge/head-name")))
        } else if has("rebase-apply/applying") {
            Some(Self::Mail)
        } else if has("rebase-apply") {
            Some(Self::Rebase(branch(data, "rebase-apply/head-name")))
        } else if has("MERGE_HEAD") {
            Some(Self::Merge)
        } else if has("CHERRY_PICK_HEAD") {
            Some(Self::CherryPick)
        } else if has("REVERT_HEAD") {
            Some(Self::Revert)
        } else if has("BISECT_START") {
            Some(Self::Bisect)
        } else {
            None
        }
    }
}

/// Reads the name of a branch from a file of git.
fn branch(data: &AbsPath, name: &str) -> Option<BranchName> {
    let path = data.as_path().join(name);
    // Opening a pipe would wait for ever, and nobody vouches for what is in here.
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut text = Vec::new();
    let file = File::open(path).ok()?;
    file.take(LONGEST).read_to_end(&mut text).ok()?;
    let name = text.trim_ascii_end().strip_prefix(b"refs/heads/")?;
    BranchName::parse(name).ok()
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Repo;

    use super::*;

    fn found(repo: &Repo) -> Option<Unfinished> {
        Unfinished::find(&AbsPath::parse(repo.at(".git")).unwrap())
    }

    /// Two branches that changed the same line.
    fn repo() -> Repo {
        let repo = Repo::new();
        repo.write("a", "one\n");
        repo.commit("First");
        repo.git(&["switch", "--quiet", "--create", "side"]);
        repo.write("a", "two\n");
        repo.commit("Theirs");
        repo.git(&["switch", "--quiet", "main"]);
        repo.write("a", "six\n");
        repo.commit("Ours");
        repo
    }

    #[test]
    fn every_kind_is_noticed_until_it_is_over() {
        let repo = repo();
        assert_eq!(found(&repo), None);
        let main = || BranchName::parse("main").ok();
        let kinds: [(&[&str], Unfinished); 5] = [
            (&["merge", "side"], Unfinished::Merge),
            (&["rebase", "side"], Unfinished::Rebase(main())),
            (&["rebase", "--apply", "side"], Unfinished::Rebase(main())),
            (&["cherry-pick", "side"], Unfinished::CherryPick),
            (&["revert", "HEAD~1"], Unfinished::Revert),
        ];
        for (command, wanted) in kinds {
            assert!(!repo.try_git(command).status.success(), "{command:?}");
            assert_eq!(found(&repo), Some(wanted), "{command:?}");
            repo.git(&[command[0], "--abort"]);
            assert_eq!(found(&repo), None, "{command:?}");
        }

        repo.git(&["checkout", "--quiet", "--detach"]);
        assert!(!repo.try_git(&["rebase", "side"]).status.success());
        assert_eq!(found(&repo), Some(Unfinished::Rebase(None)));
        repo.git(&["rebase", "--abort"]);

        repo.git(&["format-patch", "--quiet", "-1", "--output=patch", "side"]);
        assert!(!repo.try_git(&["am", "patch"]).status.success());
        assert_eq!(found(&repo), Some(Unfinished::Mail));
        repo.git(&["am", "--abort"]);

        repo.git(&["bisect", "start"]);
        assert_eq!(found(&repo), Some(Unfinished::Bisect));
    }

    #[cfg(unix)]
    #[test]
    fn a_trap_in_place_of_a_file_does_not_hold_us_up() {
        let repo = Repo::new();
        repo.write(".git/rebase-merge/end", "");
        let pipe = repo.at(".git/rebase-merge/head-name");
        let made = std::process::Command::new("mkfifo").arg(pipe).status();
        assert!(made.unwrap().success());
        assert_eq!(found(&repo), Some(Unfinished::Rebase(None)));
    }
}
