//! Starts other programs and lets go of them.

use std::io;
use std::path::Path;
use std::process::{Child, Command};

/// Starts a program that lives on by itself, also after Onyx has ended.
pub(crate) fn launch(mut command: Command) -> io::Result<()> {
    detach(&mut command);
    let program = command.get_program().to_string_lossy().into_owned();
    forget(command.spawn()?, program);
    Ok(())
}

/// Starts a program after which Onyx ends: its own next version, or the installer of that.
///
/// # Errors
///
/// Returns the error of the operating system.
pub fn start_program(program: &Path, arguments: &[&str]) -> io::Result<()> {
    let mut command = Command::new(program);
    command.args(arguments);
    // They are about the AppImage that runs now, and would be wrong for the next one.
    for name in ["APPDIR", "APPIMAGE", "ARGV0", "OWD"] {
        command.env_remove(name);
    }
    launch(command)
}

/// Waits for the end elsewhere. On Unix a program that nobody waits for would
/// stay in the list of processes until Onyx ends.
fn forget(mut child: Child, program: String) {
    let waiting = std::thread::Builder::new().name("launched".into());
    let waits = waiting.spawn(move || match child.wait() {
        Ok(status) if !status.success() => log::warn!("{program} ended with {status}"),
        Ok(_) => {}
        Err(error) => log::warn!("{program} was lost: {error}"),
    });
    if let Err(error) = waits {
        log::warn!("nobody waits for a program: {error}");
    }
}

/// Keeps the program apart from the terminal that Onyx may have been started in.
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
