//! [`Repo`]: a small git repository that disappears after the test.
//!
//! It is made with the installed `git`, but knows nothing of the person who runs
//! the test: neither their settings nor variables such as `GIT_DIR`, which are set
//! while a hook runs the tests. Settings that belong to the user are in a file of
//! their own, beside the repository.

#![allow(
    clippy::missing_panics_doc,
    clippy::expect_used,
    reason = "a fixture fails loudly"
)]

use std::path::PathBuf;
use std::process::{Command, Output};

use onyx_core::AbsPath;

use crate::Tree;

const FOLDER: &str = "repo";
const SETTINGS: &str = "settings";

/// A temporary repository on the branch `main`, without a commit.
#[derive(Debug)]
pub struct Repo(Tree);

impl Repo {
    /// Creates it.
    #[must_use]
    pub fn new() -> Self {
        let repo = Self(Tree::new(&[&format!("{FOLDER}/")]));
        let person = "[user]\n\tname = Ada\n\temail = ada@example.invalid\n";
        repo.0.write(SETTINGS, person);
        repo.git(&["init", "--quiet", "--initial-branch=main"]);
        repo
    }

    /// Its folder.
    #[must_use]
    pub fn path(&self) -> AbsPath {
        AbsPath::parse(self.at("")).expect("temporary folders are absolute")
    }

    /// The file with the settings that belong to the user.
    #[must_use]
    pub fn settings(&self) -> AbsPath {
        AbsPath::parse(self.0.at(SETTINGS)).expect("temporary folders are absolute")
    }

    /// The path of something inside, which need not exist.
    #[must_use]
    pub fn at(&self, name: &str) -> PathBuf {
        self.0.at(FOLDER).join(name)
    }

    /// Creates or replaces a file.
    pub fn write(&self, name: &str, content: &str) {
        self.0.write(&format!("{FOLDER}/{name}"), content);
    }

    /// Renames something.
    pub fn rename(&self, from: &str, to: &str) {
        self.0
            .rename(&format!("{FOLDER}/{from}"), &format!("{FOLDER}/{to}"));
    }

    /// Removes a file, or a folder with everything in it.
    pub fn remove(&self, name: &str) {
        self.0.remove(&format!("{FOLDER}/{name}"));
    }

    /// Creates a program that a shell runs.
    #[cfg(unix)]
    pub fn script(&self, name: &str, lines: &str) {
        self.write(name, &format!("#!/bin/sh\n{lines}\n"));
        self.chmod(name, 0o755);
    }

    /// Sets the permission bits.
    #[cfg(unix)]
    pub fn chmod(&self, name: &str, mode: u32) {
        self.0.chmod(&format!("{FOLDER}/{name}"), mode);
    }

    /// Commits everything there is.
    pub fn commit(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "-m", message]);
    }

    /// Adds empty commits to `main`, faster than one by one. The first has the subject
    /// `Commit 1`.
    pub fn many_commits(&self, count: usize) {
        use std::fmt::Write as _;
        let mut commits = String::new();
        for number in 1..=count {
            let subject = format!("Commit {number}");
            let length = subject.len();
            writeln!(
                commits,
                "commit refs/heads/main\ncommitter Ada <a@b> {number} +0000\ndata {length}\n{subject}"
            )
            .expect("writing to text does not fail");
        }
        self.0.write("commits", &commits);
        let commits = std::fs::File::open(self.0.at("commits")).expect("it was just written");
        let mut import = self.command(&["fast-import", "--quiet"]);
        let imported = import.stdin(commits).status();
        assert!(imported.expect("git is installed").success());
    }

    /// Runs git in it, and returns what it wrote.
    #[expect(clippy::must_use_candidate, reason = "most commands say nothing")]
    pub fn git(&self, arguments: &[&str]) -> Vec<u8> {
        let output = self.try_git(arguments);
        assert!(
            output.status.success(),
            "git {arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }

    /// Runs git in it, also when it may fail.
    #[must_use]
    pub fn try_git(&self, arguments: &[&str]) -> Output {
        self.command(arguments).output().expect("git is installed")
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.as_encoded_bytes().starts_with(b"GIT_") {
                command.env_remove(name);
            }
        }
        command
            .env("GIT_CONFIG_GLOBAL", self.settings().as_path())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_DATE", "2026-01-02T03:04:05Z")
            .env("GIT_COMMITTER_DATE", "2026-01-02T03:04:05Z")
            .env("LC_ALL", "C")
            .arg("-C")
            .arg(self.path().as_path())
            .args(arguments);
        command
    }
}

impl Default for Repo {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_are_the_same_on_every_computer() {
        let ids = [Repo::new(), Repo::new()].map(|repo| {
            repo.write("a.txt", "one");
            repo.commit("First");
            repo.git(&["rev-parse", "HEAD"])
        });
        assert_eq!(ids[0], ids[1]);
    }
}
