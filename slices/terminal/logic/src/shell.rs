//! The program behind the screen: which one to start, and what it is doing.

use std::fs::File;
#[cfg(unix)]
use std::path::PathBuf;

use alacritty_terminal::tty;
use onyx_core::AbsPath;

/// What runs in a terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Program {
    /// The shell that the user has chosen for the system.
    UsersShell,
    /// Another program with these arguments.
    Other(String, Vec<String>),
}

impl Program {
    /// `None` leaves the choice to the system.
    pub(crate) fn shell(&self) -> Option<tty::Shell> {
        match self {
            Self::Other(program, arguments) => {
                Some(tty::Shell::new(program.clone(), arguments.clone()))
            }
            // Would be started through `login`, which looks like something that
            // runs. Terminals on macOS read the settings for a login, though.
            Self::UsersShell if cfg!(target_os = "macos") => {
                let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
                Some(tty::Shell::new(shell, vec!["-l".into()]))
            }
            Self::UsersShell => None,
        }
    }
}

/// What a shell is doing at the moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Activity {
    /// The folder it is in, where the system tells.
    pub folder: Option<AbsPath>,
    /// The program that runs in it, by name, unless it waits for a command.
    /// Always `None` on Windows, where nobody can tell.
    pub running: Option<String>,
}

/// Asks the system about the shell.
#[derive(Debug)]
pub(crate) struct Watched {
    /// The process of the shell, and the terminal it is in.
    #[cfg_attr(not(unix), allow(dead_code, reason = "Windows does not tell"))]
    process: Option<(u32, File)>,
}

impl Watched {
    #[cfg(unix)]
    pub(crate) fn new(pty: &tty::Pty) -> Self {
        let terminal = pty.file().try_clone().ok();
        Self {
            process: terminal.map(|terminal| (pty.child().id(), terminal)),
        }
    }

    #[cfg(not(unix))]
    pub(crate) fn new(_: &tty::Pty) -> Self {
        Self { process: None }
    }

    #[cfg(not(unix))]
    #[expect(clippy::unused_self, reason = "the same call as on Unix")]
    pub(crate) fn activity(&self) -> Activity {
        Activity::default()
    }

    /// Blocks for a moment.
    #[cfg(unix)]
    pub(crate) fn activity(&self) -> Activity {
        let Some((shell, terminal)) = &self.process else {
            return Activity::default();
        };
        // The programs that get the keys are a group, named after its first one.
        // The shell is that itself while it waits.
        let front = rustix::termios::tcgetpgrp(terminal).ok();
        let front = front.map(|front| front.as_raw_nonzero().get().unsigned_abs());
        let front = front.filter(|front| front != shell);
        Activity {
            folder: folder_of(*shell),
            running: front.map(name_of),
        }
    }
}

/// Opens the end of the terminal that belongs to the shell, to be kept as long as
/// the terminal.
///
/// When nobody has that end open any more, reading fails. If the screen is in use
/// at that moment, the library then forgets what it has read but not yet shown,
/// which is the last words of the shell. That it has ended is told in another way.
#[cfg(unix)]
pub(crate) fn hold_open(pty: &tty::Pty) -> Option<File> {
    use rustix::fs::{Mode, OFlags};

    let name = rustix::pty::ptsname(pty.file(), Vec::new()).ok()?;
    // It must not become the terminal of Onyx itself, nor go to other programs.
    let flags = OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC;
    let end = rustix::fs::open(name, flags, Mode::empty()).ok()?;
    Some(File::from(end))
}

/// Windows reports the end of a terminal without a failure.
#[cfg(not(unix))]
pub(crate) const fn hold_open(_: &tty::Pty) -> Option<File> {
    None
}

/// Only Linux has this folder. Elsewhere it takes calls that are not worth it.
#[cfg(unix)]
fn folder_of(process: u32) -> Option<AbsPath> {
    let link: PathBuf = std::fs::read_link(format!("/proc/{process}/cwd")).ok()?;
    AbsPath::parse(link).ok()
}

#[cfg(unix)]
fn name_of(process: u32) -> String {
    let name = std::fs::read_to_string(format!("/proc/{process}/comm"));
    let name = name.map(|name| name.trim().to_owned());
    name.ok()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "A program".into())
}
