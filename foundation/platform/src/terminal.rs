//! Opens a terminal in a folder.
//!
//! Only the user knows which terminal is theirs, and most systems have no good
//! way to ask. So the known ways are tried in order until one of them starts.

use std::ffi::{OsStr, OsString};
use std::io;
use std::process::{Child, Command};

use onyx_core::AbsPath;

/// Why there is no terminal now.
#[derive(Debug, thiserror::Error)]
pub enum TerminalError {
    /// Nothing that is known is installed.
    #[error("No terminal was found{HINT}")]
    None,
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

fn start(ways: Vec<Way>, folder: &AbsPath) -> Result<(), TerminalError> {
    // A missing folder would look just like a missing program below.
    std::fs::read_dir(folder.as_path())?;
    for (program, arguments) in ways {
        let mut command = Command::new(&program);
        command.args(arguments).current_dir(folder.as_path());
        detach(&mut command);
        match command.spawn() {
            Ok(child) => {
                forget(child);
                return Ok(());
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(TerminalError::None)
}

/// Waits for the end elsewhere. On Unix a program that nobody waits for would
/// stay in the list of processes until Onyx ends.
fn forget(mut child: Child) {
    let waiting = std::thread::Builder::new().name("terminal".into());
    let waits = waiting.spawn(move || match child.wait() {
        Ok(status) if !status.success() => log::warn!("the terminal ended with {status}"),
        Ok(_) => {}
        Err(error) => log::warn!("the terminal was lost: {error}"),
    });
    if let Err(error) = waits {
        log::warn!("nobody waits for the terminal: {error}");
    }
}

/// Keeps the terminal apart from the one that Onyx may have been started in.
#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;
    use std::process::Stdio;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
}

/// A console program shares the console of its parent, or has none.
#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NEW_CONSOLE: u32 = 0x10;
    command.creation_flags(CREATE_NEW_CONSOLE);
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
mod linux {
    //! The terminals of Linux and its relatives.

    use super::{AbsPath, OsStr, OsString, Way, way};

    /// Tried in this order: what the system was set up with, then those that come
    /// with a desktop, then those that people install themselves.
    const KNOWN: [&str; 14] = [
        "xdg-terminal-exec",
        "x-terminal-emulator",
        "ptyxis",
        "kgx",
        "gnome-terminal",
        "konsole",
        "xfce4-terminal",
        "ghostty",
        "kitty",
        "alacritty",
        "wezterm",
        "foot",
        "urxvt",
        "xterm",
    ];

    pub(super) fn ways(wanted: Option<OsString>, folder: &AbsPath) -> Vec<Way> {
        let wanted = wanted.filter(|wanted| !wanted.is_empty());
        let known = KNOWN.iter().map(OsString::from);
        let programs = wanted.into_iter().chain(known);
        programs.map(|program| told(&program, folder)).collect()
    }

    /// Most terminals begin in the folder they are started in. Some hand the wish
    /// to a process that already runs somewhere else, so they are told.
    fn told(program: &OsStr, folder: &AbsPath) -> Way {
        let path = folder.as_path().as_os_str();
        let name = std::path::Path::new(program).file_name();
        let glued = |option: &str| {
            let mut option = OsString::from(option);
            option.push(path);
            option
        };
        let word = OsStr::new;
        match name.and_then(OsStr::to_str) {
            Some("gnome-terminal" | "ghostty" | "kgx" | "xfce4-terminal") => {
                way(program, &[&glued("--working-directory=")])
            }
            Some("ptyxis") => way(program, &[word("--new-window"), word("-d"), path]),
            Some("konsole") => way(program, &[word("--workdir"), path]),
            Some("wezterm") => way(program, &[word("start"), word("--cwd"), path]),
            _ => way(program, &[]),
        }
    }
}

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
