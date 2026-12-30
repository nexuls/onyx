//! Loads files with the installed `curl`, as pictures of texts are
//! ([0016](../../../../.agents/decisions/0016-curl.md)). It gets nothing of the user, and
//! what it brings is not trusted.

use std::fs::File;
use std::io::{self, Read as _, Seek as _};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::Trouble;

/// Between two looks at how far it is.
const GLANCE: Duration = Duration::from_millis(50);

/// curl ends with this if there is more than it may load.
const TOO_LARGE: i32 = 63;

/// Loads something short. Blocks.
pub(crate) fn text(address: &str, most: u64) -> Result<Vec<u8>, Trouble> {
    let mut file = tempfile::tempfile()?;
    load(address, most, &file, |_| true)?;
    file.rewind()?;
    let mut content = Vec::new();
    file.read_to_end(&mut content)?;
    Ok(content)
}

/// Loads into a file. `goes_on` hears how many bytes are there, and can end it. Blocks.
pub(crate) fn load(
    address: &str,
    most: u64,
    file: &File,
    mut goes_on: impl FnMut(u64) -> bool,
) -> Result<(), Trouble> {
    // Only tests use a server without encryption. A redirection must not lead there.
    let protocol = if address.starts_with("https://") {
        "=https"
    } else {
        "=http"
    };
    let mut curl = Command::new("curl");
    let child = onyx_platform::without_console(&mut curl)
        // Has to be the first: the settings of the user may do anything.
        .arg("--disable")
        .args(["--silent", "--fail", "--globoff", "--location"])
        .args(["--max-redirs", "5", "--connect-timeout", "20"])
        // A slow connection may take its time, but not one that stands still.
        .args(["--speed-limit", "100", "--speed-time", "30"])
        .args(["--max-filesize", &most.to_string()])
        .args(["--proto", protocol, "--proto-redir", protocol])
        .args(["--url", address])
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                Trouble::NoCurl
            } else {
                Trouble::Disk(error)
            }
        })?;
    let mut child = Running(child);
    let status = loop {
        if let Some(status) = child.0.try_wait()? {
            break status;
        }
        let length = file.metadata()?.len();
        // Servers need not say how much they send.
        if length > most {
            return Err(Trouble::NoSense);
        }
        if !goes_on(length) {
            return Err(Trouble::Stopped);
        }
        thread::sleep(GLANCE);
    };
    match status.code() {
        Some(0) => Ok(()),
        Some(TOO_LARGE) => Err(Trouble::NoSense),
        _ => {
            log::info!("curl ended with {status} for {address}");
            Err(Trouble::NoAnswer)
        }
    }
}

/// Ends with whoever wanted the file.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        // Both fail only if it has ended.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
