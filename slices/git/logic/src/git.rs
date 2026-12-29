//! [`Git`]: the program the user has installed, and how every command starts.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use onyx_core::AbsPath;

use crate::settings::Settings;

const PROGRAM: &str = if cfg!(windows) { "git.exe" } else { "git" };

/// Variables that point git to another repository, or change how it reads names. They
/// are set when Onyx is started from a hook, for example. The first group is that of
/// `git rev-parse --local-env-vars`, which git itself removes when it goes to
/// another repository.
const MISLEADING: [&str; 21] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_PARAMETERS",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_INTERNAL_SUPER_PREFIX",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
    "GIT_EXTERNAL_DIFF",
    "GIT_GLOB_PATHSPECS",
    "GIT_ICASE_PATHSPECS",
    "GIT_NOGLOB_PATHSPECS",
    "GIT_NAMESPACE",
];

/// An installed git.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Git {
    program: PathBuf,
    users_settings: Option<AbsPath>,
}

impl Git {
    /// Finds the program, or `None` if there is none. Reads folders, so it blocks.
    #[must_use]
    pub fn find() -> Option<Self> {
        Self::find_in(&std::env::var_os("PATH")?)
    }

    /// Finds it in a list of folders such as `PATH`. Blocks as well.
    ///
    /// Relative ones are left out. They would be searched from the folder that is on
    /// screen, and a `git` lying there is not the one of the user.
    #[must_use]
    pub fn find_in(folders: &OsStr) -> Option<Self> {
        let folders = std::env::split_paths(folders).filter(|folder| folder.is_absolute());
        let program = folders
            .map(|folder| folder.join(PROGRAM))
            .find(|file| is_program(file) && !is_stand_in(file))?;
        Some(Self {
            program,
            users_settings: None,
        })
    }

    /// Takes the settings of the user from this file, in place of theirs and of those
    /// of the system. For tests, which must not depend on the computer.
    #[must_use]
    pub fn with_users_settings(mut self, file: AbsPath) -> Self {
        self.users_settings = Some(file);
        self
    }

    /// Another program in its place, for tests.
    #[cfg(all(test, unix))]
    pub(crate) const fn at(program: PathBuf) -> Self {
        Self {
            program,
            users_settings: None,
        }
    }

    /// The program with the settings of the user, for whatever comes.
    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        for name in MISLEADING {
            command.env_remove(name);
        }
        if let Some(file) = &self.users_settings {
            command.env("GIT_CONFIG_GLOBAL", file.as_path());
            command.env("GIT_CONFIG_NOSYSTEM", "1");
        }
        command
    }

    /// A command that may change a repository, with everything that git does for that in
    /// a terminal, except that nobody sits at one. Whatever still has to be asked needs a
    /// window, or fails.
    pub(crate) fn acts_in(&self, folder: &AbsPath) -> Command {
        let mut command = self.command();
        command
            .env("GIT_TERMINAL_PROMPT", "0")
            // SSH would otherwise ask in the terminal that Onyx was started from.
            .env("SSH_ASKPASS_REQUIRE", "force")
            .env_remove("GPG_TTY")
            // Does nothing, successfully.
            .env("GIT_EDITOR", ":")
            .arg("-C")
            .arg(folder.as_path());
        command
    }

    /// A command that only reads, in a folder. `settings` keep the repository there
    /// from running programs. The caller adds what to do.
    pub(crate) fn reads_in(&self, folder: &AbsPath, settings: &Settings) -> Command {
        let mut command = self.command();
        settings.apply(&mut command);
        command
            // Reading would otherwise lock and rewrite the index, in the way of a git
            // that runs in a terminal, and call a hook afterwards.
            .env("GIT_OPTIONAL_LOCKS", "0")
            // Missing objects of a partial clone would be fetched, with programs that
            // the repository names. Older versions know only the second one: there is
            // no way of transport called "none", so nothing is allowed.
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "none")
            .env("GIT_TERMINAL_PROMPT", "0")
            // A file called `*.rs` is just that.
            .env("GIT_LITERAL_PATHSPECS", "1")
            .arg("--no-pager")
            .arg("-C")
            .arg(folder.as_path());
        command
    }
}

/// On a Mac there is always a `/usr/bin/git`. Without the tools for developers it does
/// nothing but ask the user to install them, in a window that nobody asked for.
#[cfg(target_os = "macos")]
fn is_stand_in(file: &Path) -> bool {
    use std::process::Stdio;
    if file != Path::new("/usr/bin/git") {
        return false;
    }
    // Says where the tools are, and fails if there are none. It opens no window.
    let tools = Command::new("/usr/bin/xcode-select")
        .arg("--print-path")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    !tools.is_ok_and(|tools| tools.success())
}

#[cfg(not(target_os = "macos"))]
const fn is_stand_in(_: &Path) -> bool {
    false
}

#[cfg(unix)]
fn is_program(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(file)
        .is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_program(file: &Path) -> bool {
    file.is_file()
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn only_a_program_in_an_absolute_folder_is_found() {
        let tree = Tree::new(&["folder/git/", "text/git", "right/git", "later/git"]);
        for name in ["right/git", "later/git"] {
            tree.chmod(name, 0o755);
        }
        let folders = ["", ".", "bin"].map(PathBuf::from).into_iter();
        let ours = ["missing", "folder", "text", "right", "later"].map(|name| tree.at(name));
        let list = std::env::join_paths(folders.chain(ours)).unwrap();
        let found = Git::find_in(&list).unwrap();
        assert_eq!(found.program, tree.at("right/git"));
        assert_eq!(Git::find_in(OsStr::new("::.")), None);
    }

    #[test]
    fn variables_that_mislead_git_are_removed() {
        let git = Git::find().unwrap();
        let folder = AbsPath::parse("/").unwrap();
        let command = git.reads_in(&folder, &Settings::always());
        let removed: Vec<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .collect();
        // Set again by our own settings.
        assert_eq!(removed.len(), MISLEADING.len() - 1);
        // What git itself considers to belong to one repository.
        let list = Command::new(&git.program)
            .args(["rev-parse", "--local-env-vars"])
            .output();
        for name in String::from_utf8(list.unwrap().stdout).unwrap().lines() {
            assert!(MISLEADING.contains(&name), "{name}");
        }
    }
}
