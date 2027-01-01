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

/// The folder in which the desktop keeps the trash of the home drive.
///
/// `None` where the system has calls for the trash, and none are needed.
#[must_use]
pub fn trash_folder() -> Option<AbsPath> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    below(&user_data()?, &["Trash"])
}

/// Where Onyx keeps what is neither a setting nor can be made again, such as the cookies of
/// its browser.
#[must_use]
pub fn data_folder() -> Option<AbsPath> {
    let base = if cfg!(target_os = "windows") {
        return below(&from_env("LOCALAPPDATA")?, &["onyx", "data"]);
    } else if cfg!(target_os = "macos") {
        below(&home_folder()?, &["Library", "Application Support"])?
    } else {
        user_data()?
    };
    below(&base, &["onyx"])
}

/// `$XDG_DATA_HOME`, or its default.
pub(crate) fn user_data() -> Option<AbsPath> {
    from_env("XDG_DATA_HOME").or_else(|| below(&home_folder()?, &[".local", "share"]))
}

/// Where all programs of the desktop keep small pictures of files (PRV-09).
///
/// `None` where the system has no such folder.
#[must_use]
pub fn thumbnail_folder() -> Option<AbsPath> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    below(&user_cache()?, &["thumbnails"])
}

/// Where Onyx keeps what it can make again at any time (PRV-12).
#[must_use]
pub fn cache_folder() -> Option<AbsPath> {
    let base = if cfg!(target_os = "windows") {
        from_env("LOCALAPPDATA")?
    } else if cfg!(target_os = "macos") {
        below(&home_folder()?, &["Library", "Caches"])?
    } else {
        user_cache()?
    };
    below(&base, &["onyx"])
}

/// `$XDG_CACHE_HOME`, or its default.
fn user_cache() -> Option<AbsPath> {
    from_env("XDG_CACHE_HOME").or_else(|| below(&home_folder()?, &[".cache"]))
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
