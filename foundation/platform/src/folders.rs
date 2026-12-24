//! Where each system keeps settings and shared data.

use std::env;

use onyx_core::{AbsPath, EntryName};

/// The folder for the settings of Onyx, or `None` when the system does not say
/// where the user's files are.
#[must_use]
pub fn settings_folder() -> Option<AbsPath> {
    let base = if cfg!(target_os = "windows") {
        from_env("APPDATA")?
    } else if cfg!(target_os = "macos") {
        below(&from_env("HOME")?, &["Library", "Application Support"])?
    } else {
        config_folder()?
    };
    below(&base, &["onyx"])
}

/// The home folder of the user, if the system knows it.
#[must_use]
pub fn home_folder() -> Option<AbsPath> {
    AbsPath::parse(env::home_dir()?).ok()
}

/// `$XDG_CONFIG_HOME`, or its default.
pub(crate) fn config_folder() -> Option<AbsPath> {
    from_env("XDG_CONFIG_HOME").or_else(|| below(&from_env("HOME")?, &[".config"]))
}

/// The value of a variable as a path. The XDG specification says to ignore
/// relative paths, which parsing does.
pub(crate) fn from_env(name: &str) -> Option<AbsPath> {
    AbsPath::parse(env::var_os(name)?).ok()
}

pub(crate) fn below(folder: &AbsPath, names: &[&str]) -> Option<AbsPath> {
    names.iter().try_fold(folder.clone(), |folder, name| {
        Some(folder.join(&EntryName::parse(name).ok()?))
    })
}
