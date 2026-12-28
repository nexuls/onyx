//! Opens a terminal in a folder.
//!
//! Only the user knows which terminal is theirs, and most systems have no good
//! way to ask. So the known ways are tried in order until one of them starts.

use std::ffi::{OsStr, OsString};
use std::io;
use std::process::Command;

use onyx_core::{AbsPath, CommandLine};

use crate::launch::launch;

/// Why there is no terminal now.
#[derive(Debug, thiserror::Error)]
pub enum TerminalError {
    /// Nothing that is known is installed.
    #[error("No terminal was found{HINT}")]
    None,
    /// The program that the user named is not installed.
    #[error("There is no program “{0}”")]
    Missing(String),
    /// The folder is gone or closed to the user, or the terminal did not start.
    #[error(transparent)]
    Refused(#[from] io::Error),
}

const HINT: &str = if cfg!(target_os = "linux") {
    ". The variable TERMINAL can name one"
} else {
    ""
};

/// One way to start a terminal: a program and what to tell it.
type Way = (OsString, Vec<OsString>);

/// Opens a new terminal window in this folder. Blocks for a moment.
///
/// # Errors
///
/// Fails when no terminal could be started. What happens to the terminal later is
/// not noticed.
pub fn open_terminal(folder: &AbsPath) -> Result<(), TerminalError> {
    start(ways(folder), folder)
}

/// Starts the terminal that the user named, in this folder. Blocks for a moment.
///
/// # Errors
///
/// Fails when it could not be started.
pub fn open_terminal_with(program: &CommandLine, folder: &AbsPath) -> Result<(), TerminalError> {
    start(vec![named(program, folder)], folder).map_err(|error| match error {
        TerminalError::None => TerminalError::Missing(program.program().to_owned()),
        TerminalError::Missing(_) | TerminalError::Refused(_) => error,
    })
}

/// Arguments of the user are left alone, as they may already say where to begin.
fn named(program: &CommandLine, folder: &AbsPath) -> Way {
    let name = OsStr::new(program.program());
    #[cfg(all(unix, not(target_os = "macos")))]
    if program.arguments().is_empty() {
        return linux::told(name, folder);
    }
    let _ = folder;
    let arguments = program.arguments().iter().map(OsString::from);
    (name.to_owned(), arguments.collect())
}

/// Runs a command in a new terminal window, which starts in this folder.
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn run_in_terminal(command: &[OsString], folder: &AbsPath) -> Result<(), TerminalError> {
    let wanted = std::env::var_os("TERMINAL");
    start(linux::around(wanted, command), folder)
}

fn start(ways: Vec<Way>, folder: &AbsPath) -> Result<(), TerminalError> {
    // A missing folder would look just like a missing program below.
    std::fs::read_dir(folder.as_path())?;
    for (program, arguments) in ways {
        let mut command = Command::new(&program);
        command.args(arguments).current_dir(folder.as_path());
        match launch(command) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(TerminalError::None)
}

fn way(program: impl AsRef<OsStr>, arguments: &[&OsStr]) -> Way {
    let arguments = arguments.iter().map(|&argument| argument.to_owned());
    (program.as_ref().to_owned(), arguments.collect())
}

#[cfg(target_os = "macos")]
fn ways(folder: &AbsPath) -> Vec<Way> {
    let words = ["-a", "Terminal"].map(OsStr::new);
    vec![way(
        "open",
        &[words[0], words[1], folder.as_path().as_os_str()],
    )]
}

/// The dot is the folder that the program starts in. Written out, a `;` in its
/// name would mean a second command to Windows Terminal.
#[cfg(windows)]
fn ways(_: &AbsPath) -> Vec<Way> {
    let here = ["-d", "."].map(OsStr::new);
    vec![
        way("wt.exe", &here),
        way("powershell.exe", &[]),
        way("cmd.exe", &[]),
    ]
}

#[cfg(all(unix, not(target_os = "macos")))]
fn ways(folder: &AbsPath) -> Vec<Way> {
    linux::ways(std::env::var_os("TERMINAL"), folder)
}

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;

#[cfg(test)]
#[cfg(all(unix, not(target_os = "macos")))]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn the_wish_of_the_user_comes_first() {
        let folder = AbsPath::parse("/data/my files").unwrap();
        let ways = linux::ways(Some("/opt/bin/ghostty".into()), &folder);
        let wanted = "--working-directory=/data/my files".into();
        assert_eq!(ways[0], ("/opt/bin/ghostty".into(), vec![wanted]));
        assert_eq!(ways[1].0, "xdg-terminal-exec");
        // Set, but to nothing.
        assert_eq!(linux::ways(Some("".into()), &folder), ways[1..]);
    }

    #[test]
    fn a_named_one_is_told_the_folder_unless_it_has_arguments() {
        let folder = AbsPath::parse("/data").unwrap();
        let named = |text| named(&CommandLine::parse(text).unwrap(), &folder).1;
        assert_eq!(named("ghostty"), ["--working-directory=/data"]);
        assert_eq!(named("ghostty --quiet"), ["--quiet"]);
    }

    #[test]
    fn the_first_that_exists_starts_in_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        let path = AbsPath::parse(folder.path().canonicalize().unwrap()).unwrap();
        let script = OsStr::new("pwd > part && mv part here");
        let ways = vec![
            way("onyx-no-such-terminal", &[]),
            way("sh", &[OsStr::new("-c"), script]),
            way("sh", &[OsStr::new("-c"), OsStr::new("touch second")]),
        ];
        start(ways, &path).unwrap();
        let begun = Instant::now();
        let here = loop {
            if let Ok(here) = std::fs::read_to_string(folder.path().join("here")) {
                break here;
            }
            assert!(begun.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(here.trim_end(), path.as_path().to_str().unwrap());
        assert!(!folder.path().join("second").exists());
    }

    #[test]
    fn it_says_what_is_missing() {
        let folder = tempfile::tempdir().unwrap();
        let path = AbsPath::parse(folder.path()).unwrap();
        let ways = || vec![way("onyx-no-such-terminal", &[])];
        assert!(matches!(start(ways(), &path), Err(TerminalError::None)));
        drop(folder);
        let gone = start(ways(), &path);
        assert!(matches!(gone, Err(TerminalError::Refused(_))));
    }
}
