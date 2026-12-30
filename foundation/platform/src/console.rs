//! Runs programs for the command line without a window of their own.
//!
//! Onyx has no console on Windows, so the system would open one for each such program, and
//! a black window would flash up. Elsewhere there is nothing to do.

use std::process::Command;

/// To be called for every program that is not meant to be seen.
#[cfg(windows)]
pub fn without_console(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW)
}

/// To be called for every program that is not meant to be seen.
#[cfg(not(windows))]
pub const fn without_console(command: &mut Command) -> &mut Command {
    command
}
