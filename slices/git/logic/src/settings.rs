//! [`Settings`]: what keeps a repository from running programs while it is read.
//!
//! They are handed over in the environment. The option `-c` would split
//! `filter.a=b.clean=` at the first `=`, and miss a filter that is called `a=b`.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::Command;

use crate::GitError;
use crate::os_bytes::os_string;

/// Settings that win over those of the user and of the repository.
#[derive(Debug)]
pub(crate) struct Settings(Vec<(OsString, OsString)>);

/// Git writes names in lower case, except for the middle part.
const MONITOR: &str = "core.fsmonitor";
/// Whether this names programs that git runs when it reads: content filters, and those that
/// merge two versions of a file, for finding out where a merge would lead.
fn has_program(name: &[u8]) -> bool {
    let merges = name.starts_with(b"merge.") && name.ends_with(b".driver");
    merges || name.starts_with(b"filter.")
}

impl Settings {
    /// Those that hold for every repository. They are enough for commands that look
    /// at no file, such as [`LIST`](Self::LIST).
    pub(crate) fn always() -> Self {
        let settings = [(MONITOR, "false"), ("safe.bareRepository", "explicit")];
        Self(
            settings
                .map(|(name, value)| (name.into(), value.into()))
                .to_vec(),
        )
    }

    /// The arguments that list the settings with their origin, for
    /// [`for_repository`](Self::for_repository).
    pub(crate) const LIST: [&str; 4] = ["config", "--list", "--show-scope", "-z"];

    /// Adds what a certain repository needs, from the list of its settings.
    ///
    /// A content filter is a program that changes files on their way into and out of a
    /// repository, and even `git status` runs it. Those of the user stay, or files of
    /// Git LFS would look changed. Whatever the repository sets itself is set back to
    /// what the user has, or to nothing. The same holds for programs that merge a file. It
    /// counts as a conflict without them, which changes nothing about its name.
    ///
    /// Fails when the list cannot be understood, or when it lacks our own settings.
    /// Then git ignored them, and would ignore the new ones too.
    pub(crate) fn for_repository(list: &[u8]) -> Result<Self, GitError> {
        let mut protected = false;
        let mut users = BTreeMap::new();
        let mut its_own = BTreeMap::new();
        for (scope, name, value) in parse(list)? {
            match scope {
                b"command" => protected |= name == MONITOR.as_bytes() && value == b"false",
                _ if !has_program(name) => {}
                // The last one counts, as it does for git.
                b"system" | b"global" => _ = users.insert(name, value),
                // `local` and `worktree`, and whatever git may invent.
                _ => _ = its_own.insert(name, value),
            }
        }
        if !protected {
            return Err(GitError::Unprotected);
        }
        let mut settings = Self::always();
        for name in its_own.into_keys() {
            let value = users.get(name).copied().unwrap_or_else(|| {
                // A filter that is required and missing would be a failure.
                if name.ends_with(b".required") {
                    b"false"
                } else {
                    b""
                }
            });
            let pair = os_string(name).zip(os_string(value));
            settings.0.push(pair.ok_or(GitError::Unprotected)?);
        }
        Ok(settings)
    }

    /// Hands them to a command.
    pub(crate) fn apply(&self, command: &mut Command) {
        command.env("GIT_CONFIG_COUNT", self.0.len().to_string());
        for (number, (name, value)) in self.0.iter().enumerate() {
            command.env(format!("GIT_CONFIG_KEY_{number}"), name);
            command.env(format!("GIT_CONFIG_VALUE_{number}"), value);
        }
    }

    /// The value that will be set, for tests.
    #[cfg(test)]
    fn get(&self, name: &str) -> Option<&std::ffi::OsStr> {
        let found = self.0.iter().find(|(own, _)| own == name);
        found.map(|(_, value)| value.as_os_str())
    }
}

/// Origin, name and value.
pub(crate) type Setting<'a> = (&'a [u8], &'a [u8], &'a [u8]);

/// Splits `origin NUL name LF value NUL`. The line break is missing after a name
/// without a value.
pub(crate) fn parse(list: &[u8]) -> Result<Vec<Setting<'_>>, GitError> {
    let mut parts = list.split(|byte| *byte == 0);
    // After the last NUL.
    if parts.next_back() != Some(b"") {
        return Err(GitError::Unprotected);
    }
    let mut settings = Vec::new();
    while let Some(scope) = parts.next() {
        let setting = parts.next().ok_or(GitError::Unprotected)?;
        let end = setting.iter().position(|byte| *byte == b'\n');
        let (name, value) = match end {
            Some(end) => (&setting[..end], &setting[end + 1..]),
            None => (setting, &b""[..]),
        };
        settings.push((scope, name, value));
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;

    const OURS: &str = "command\0core.fsmonitor\nfalse\0";

    fn settings(list: &str) -> Result<Settings, GitError> {
        Settings::for_repository(format!("{list}{OURS}").as_bytes())
    }

    #[test]
    fn filters_of_the_repository_lose_their_programs() {
        let settings = settings(
            "local\0filter.a.b=c.clean\nrm\0local\0filter.a.b=c.required\ntrue\0\
             worktree\0filter.w.process\nrm\0new\0filter.n.smudge\0local\0user.name\nAda\0\
             local\0merge.m.driver\nrm\0local\0merge.ff\nonly\0",
        )
        .unwrap();
        for (name, value) in [
            ("filter.a.b=c.clean", ""),
            ("filter.a.b=c.required", "false"),
            ("filter.w.process", ""),
            ("filter.n.smudge", ""),
            ("merge.m.driver", ""),
        ] {
            assert_eq!(settings.get(name), Some(OsStr::new(value)), "{name}");
        }
        assert_eq!(settings.get("user.name"), None);
        assert_eq!(settings.get("merge.ff"), None);
    }

    #[test]
    fn filters_of_the_user_stay_and_win() {
        let settings = settings(
            "system\0filter.lfs.clean\nold\0global\0filter.lfs.clean\nlfs\nclean\0\
             global\0filter.lfs.process\nlfs\0local\0filter.lfs.clean\nrm\0",
        )
        .unwrap();
        assert_eq!(
            settings.get("filter.lfs.clean"),
            Some(OsStr::new("lfs\nclean"))
        );
        assert_eq!(settings.get("filter.lfs.process"), None);
    }

    #[test]
    fn nothing_is_read_when_git_ignored_our_settings() {
        for list in [
            "",
            "local\0core.fsmonitor\nfalse\0",
            "command\0core.fsmonitor\ntrue\0",
            "command\0core.fsmonitor\nfalse",
            "command\0core.fsmonitor\nfalse\0local\0",
        ] {
            let result = Settings::for_repository(list.as_bytes());
            assert!(matches!(result, Err(GitError::Unprotected)), "{list:?}");
        }
    }
}
