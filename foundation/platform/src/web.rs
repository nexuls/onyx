//! Loads files from the web with the installed `curl`
//! ([0016](../../../.agents/decisions/0016-curl.md)).
//!
//! It gets nothing of the user: no settings, cookies or passwords. What it brings is not
//! trusted, and whoever asks has to look at it with that in mind. Only `http` and `https`
//! are possible, also after a redirection, so an address cannot lead to a file of this
//! computer or to a mail server.

use std::fs::File;
use std::io;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::Duration;

use crate::without_console;

/// Between two looks at how far it is.
const GLANCE: Duration = Duration::from_millis(20);

/// curl ends with this if there is more than it may load.
const TOO_LARGE: i32 = 63;

/// How long a server may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Patience {
    /// All of it has to be here after so many seconds.
    Seconds(u32),
    /// As long as something comes, for large files.
    WhileItMoves,
}

/// Where a redirection may lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Redirection {
    /// To addresses that begin in the same way, so never from `https` to `http`.
    AsSafe,
    /// To any address of the web.
    Anywhere,
}

/// What is allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// So many bytes at most.
    pub most: u64,
    /// For how long.
    pub patience: Patience,
    /// Where it may lead.
    pub redirection: Redirection,
}

/// Why nothing was loaded.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The program is missing.
    #[error("the program curl is missing")]
    NoCurl,
    /// There is more than was allowed.
    #[error("there is more than expected")]
    TooLarge,
    /// Nobody wants it any more.
    #[error("it was stopped")]
    Stopped,
    /// No connection, or the server refuses.
    #[error("curl ended with {0}")]
    NoAnswer(ExitStatus),
    /// The file cannot be written, or the program not started.
    #[error(transparent)]
    Disk(#[from] io::Error),
}

/// Loads into a file. `goes_on` hears how many bytes are there, and can end it. Blocks.
///
/// # Errors
///
/// Fails when the server gives no good answer, and when a limit is reached.
pub fn load(
    address: &str,
    limits: Limits,
    file: &File,
    goes_on: impl FnMut(u64) -> bool,
) -> Result<(), LoadError> {
    load_with(Command::new("curl"), address, limits, file, goes_on)
}

fn load_with(
    mut curl: Command,
    address: &str,
    limits: Limits,
    file: &File,
    mut goes_on: impl FnMut(u64) -> bool,
) -> Result<(), LoadError> {
    let protocols = match limits.redirection {
        Redirection::Anywhere => "=http,https",
        Redirection::AsSafe if address.starts_with("https://") => "=https",
        // Only tests use a server without encryption.
        Redirection::AsSafe => "=http",
    };
    without_console(&mut curl)
        // Has to be the first: the settings of the user may do anything.
        .arg("--disable")
        .args(["--silent", "--fail", "--globoff", "--location"])
        .args(["--max-redirs", "5", "--connect-timeout", "20"])
        .args(["--max-filesize", &limits.most.to_string()])
        .args(["--proto", protocols, "--proto-redir", protocols]);
    match limits.patience {
        Patience::Seconds(seconds) => curl.args(["--max-time", &seconds.to_string()]),
        Patience::WhileItMoves => curl.args(["--speed-limit", "100", "--speed-time", "30"]),
    };
    let child = curl
        .args(["--url", address])
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                LoadError::NoCurl
            } else {
                LoadError::Disk(error)
            }
        })?;
    let mut child = Running(child);
    let status = loop {
        if let Some(status) = child.0.try_wait()? {
            break status;
        }
        let length = file.metadata()?.len();
        // Servers need not say how much they send.
        if length > limits.most {
            return Err(LoadError::TooLarge);
        }
        if !goes_on(length) {
            return Err(LoadError::Stopped);
        }
        thread::sleep(GLANCE);
    };
    match status.code() {
        Some(0) => Ok(()),
        Some(TOO_LARGE) => Err(LoadError::TooLarge),
        _ => Err(LoadError::NoAnswer(status)),
    }
}

/// Never left alone, whatever happens here.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        // Both fail only if it has ended.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests;
