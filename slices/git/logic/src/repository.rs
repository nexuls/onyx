//! [`Repository`]: finds the repository around a folder, and reads from it.

use std::process::Command;
use std::sync::Arc;

use onyx_core::AbsPath;
use onyx_jobs::Control;

use crate::diff::read_new_files;
use crate::os_bytes::os_string;
use crate::process::{run, stream};
use crate::settings::Settings;
use crate::{Diff, DiffOf, Git, GitError, Read, RepoPath, Status, Unfinished};

/// A repository with files in a folder. It may be gone by now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repository {
    git: Git,
    root: AbsPath,
}

/// Why it is not known whether a folder is in a repository.
#[derive(Debug, thiserror::Error)]
pub enum FindError {
    /// The repository belongs to somebody else, and the user has not said in
    /// `safe.directory` that it can be trusted.
    #[error("the repository belongs to another user")]
    Foreign,
    /// Git gave no answer.
    #[error(transparent)]
    Git(#[from] GitError),
}

/// What git says when there is nothing to show. In English, since the command that
/// says it is told to use that.
const NO_REPOSITORY: [&str; 3] = [
    "not a git repository",
    // Inside of `.git`, or of a repository without files.
    "must be run in a work tree",
    "cannot use bare repository",
];

impl Repository {
    /// Finds the repository that a folder belongs to, if there is one. Blocks.
    ///
    /// # Errors
    ///
    /// Fails when git does, or refuses to look because of the owner.
    pub fn around(
        folder: &AbsPath,
        git: &Git,
        control: &Control,
    ) -> Result<Option<Self>, FindError> {
        if !has_git_around(folder) {
            return Ok(None);
        }
        let mut command = git.reads_in(folder, &Settings::always());
        command
            .env("LC_ALL", "C")
            .args(["rev-parse", "--show-toplevel"]);
        let answer = match run(&mut command, control) {
            Ok(answer) => answer,
            Err(GitError::Failed { words })
                if NO_REPOSITORY.iter().any(|no| words.contains(no)) =>
            {
                return Ok(None);
            }
            Err(GitError::Failed { words }) if words.contains("dubious ownership") => {
                return Err(FindError::Foreign);
            }
            Err(error) => return Err(error.into()),
        };
        let root = path(&answer);
        // With `core.worktree` a repository can claim any folder, such as the whole
        // disk. An ordinary one has its `.git` there, also as a submodule or as a
        // further worktree, where it is a file.
        let root = root.filter(|root| root.as_path().join(".git").symlink_metadata().is_ok());
        Ok(root.map(|root| Self {
            git: git.clone(),
            root,
        }))
    }

    /// Its top folder. Links on the way are resolved, so the path can be another one
    /// than that of the folder it was found from.
    #[must_use]
    pub const fn root(&self) -> &AbsPath {
        &self.root
    }

    /// Its branch and its changed files. Blocks.
    ///
    /// # Errors
    ///
    /// As for [`read`](Self::read), and when the answer cannot be understood.
    pub fn status(&self, control: &Control) -> Result<Status, GitError> {
        Status::parse(&self.read(&Read::Status, control)?)
    }

    /// What changed in its files. Blocks.
    ///
    /// # Errors
    ///
    /// As for [`status`](Self::status).
    pub fn diff(&self, of: &DiffOf, control: &Control) -> Result<Diff, GitError> {
        let ask = |read| {
            let answer = self.read(&read, control).map_err(|error| {
                // Without a repository git compares any two files, and explains how. If it
                // is gone, that is what has to be said.
                self.folder("--git-dir", control).err().unwrap_or(error)
            });
            Diff::parse(&answer?)
        };
        match of {
            DiffOf::Commit(id) => {
                let mut diff = ask(Read::Commit(id.clone()))?;
                // If it is a stash, another commit has the files that git did not know.
                let stashes = self.stashes(control)?;
                let stash = stashes.into_iter().find(|stash| stash.id == *id);
                if let Some(new_files) = stash.and_then(|stash| stash.new_files) {
                    diff.files.extend(ask(Read::Commit(new_files))?.files);
                }
                Ok(diff)
            }
            DiffOf::Current => {
                let mut diff = ask(Read::Staged)?;
                diff.staged = Some(diff.files.len());
                diff.files.extend(ask(Read::Unstaged)?.files);
                let list = self.read(&Read::NewFiles, control)?;
                let new = read_new_files(&list, &self.root, control)?;
                diff.files.extend(new.into_iter().map(Arc::new));
                Ok(diff)
            }
        }
    }

    /// The merge, rebase or other work that was stopped half way, if there is one.
    /// Blocks.
    ///
    /// # Errors
    ///
    /// Fails when git cannot tell where it keeps such things.
    pub fn unfinished(&self, control: &Control) -> Result<Option<Unfinished>, GitError> {
        let data = self.folder("--git-dir", control)?;
        Ok(Unfinished::find(&data))
    }

    /// A repository inside this one.
    pub(crate) fn inside(&self, path: &RepoPath) -> Self {
        Self {
            git: self.git.clone(),
            root: path.in_folder(&self.root),
        }
    }

    /// The same repository, read by another program.
    #[cfg(all(test, unix))]
    pub(crate) fn with_git(self, git: Git) -> Self {
        Self { git, ..self }
    }

    /// A command that reads from this repository and from no other.
    ///
    /// If `.git` is gone, git would go on looking in the folders around it. It could
    /// then answer for a repository that this one was in.
    pub(crate) fn command(&self, settings: &Settings) -> Command {
        let mut command = self.git.reads_in(&self.root, settings);
        if let Some(parent) = self.root.parent() {
            command.env("GIT_CEILING_DIRECTORIES", parent.as_path());
        }
        command
    }

    /// A command that may change this repository.
    pub(crate) fn changes(&self) -> Command {
        let mut command = self.git.acts_in(&self.root);
        if let Some(parent) = self.root.parent() {
            command.env("GIT_CEILING_DIRECTORIES", parent.as_path());
        }
        command
    }

    /// Asks where a file or folder of git lies, which settings can have moved.
    pub(crate) fn path_of(&self, what: &str, control: &Control) -> Result<AbsPath, GitError> {
        let mut command = self.command(&Settings::always());
        command.args(["rev-parse", "--path-format=absolute", "--git-path", what]);
        path(&run(&mut command, control)?).ok_or(GitError::Misunderstood)
    }

    /// Asks where git keeps something.
    pub(crate) fn folder(&self, which: &str, control: &Control) -> Result<AbsPath, GitError> {
        let mut command = self.command(&Settings::always());
        command.args(["rev-parse", "--path-format=absolute", which]);
        path(&run(&mut command, control)?).ok_or(GitError::Misunderstood)
    }

    /// Asks it something, without running programs that it names. Blocks.
    ///
    /// # Errors
    ///
    /// Fails when git does, when the job is cancelled, and when it is not certain that
    /// the repository runs nothing.
    pub fn read(&self, read: &Read, control: &Control) -> Result<Vec<u8>, GitError> {
        run(&mut self.question(read, control)?, control)
    }

    /// As [`read`](Self::read), but hands over the answer while git still writes it.
    /// An empty chunk says that nothing came for a moment.
    pub(crate) fn stream(
        &self,
        read: &Read,
        control: &Control,
        take: impl FnMut(&[u8]),
    ) -> Result<(), GitError> {
        stream(&mut self.question(read, control)?, control, take)
    }

    fn question(&self, read: &Read, control: &Control) -> Result<Command, GitError> {
        // Listed each time, since they can change. This itself runs nothing.
        let mut list = self.command(&Settings::always());
        let list = run(list.args(Settings::LIST), control)?;
        let settings = Settings::for_repository(&list)?;
        let mut command = self.command(&settings);
        command.args(read.arguments());
        Ok(command)
    }
}

/// Whether it is worth to start git. Most folders are in no repository, and the user
/// may walk through many of them.
fn has_git_around(folder: &AbsPath) -> bool {
    // Git, too, goes up from where a link leads.
    let Ok(folder) = folder.as_path().canonicalize() else {
        // It says best what is wrong.
        return true;
    };
    let mut around = folder.ancestors();
    around.any(|folder| folder.join(".git").symlink_metadata().is_ok())
}

/// A path that git wrote. Only the last line break is not part of it.
fn path(answer: &[u8]) -> Option<AbsPath> {
    let path = answer.strip_suffix(b"\n").unwrap_or(answer);
    AbsPath::parse(os_string(path)?).ok()
}

#[cfg(test)]
mod tests;
