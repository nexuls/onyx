//! Which folder the first tab shows.

use std::env;

use onyx_core::AbsPath;

/// The folder named on the command line, else the home folder. `None` means the
/// system knows no folder at all.
pub(crate) fn folder() -> Option<AbsPath> {
    named().or_else(onyx_platform::home_folder).or_else(current)
}

fn named() -> Option<AbsPath> {
    let argument = env::args_os().nth(1)?;
    // Joining an absolute path gives that path.
    let path = env::current_dir().unwrap_or_default().join(argument);
    AbsPath::parse(path)
        .inspect_err(|error| log::warn!("cannot open the given folder: {error}"))
        .ok()
}

fn current() -> Option<AbsPath> {
    AbsPath::parse(env::current_dir().ok()?).ok()
}
