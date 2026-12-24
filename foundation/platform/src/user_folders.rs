//! The standard folders of the user, such as Documents.
//!
//! Linux names them in the user's language and lets the user move them, so they
//! are read from `user-dirs.dirs`. The other systems keep fixed names below the
//! home folder and only translate them for display.

use std::fs;

use onyx_core::{AbsPath, StandardFolder};

use crate::folders::{below, config_folder};
use crate::home_folder;

/// The standard folders that exist, in the order to show them.
#[must_use]
pub fn user_folders() -> Vec<(StandardFolder, AbsPath)> {
    let Some(home) = home_folder() else {
        return Vec::new();
    };
    let settings = config_folder()
        .filter(|_| cfg!(target_os = "linux"))
        .and_then(|config| below(&config, &["user-dirs.dirs"]))
        .and_then(|file| fs::read_to_string(file.as_path()).ok());
    let folder = |kind| {
        let folder = match &settings {
            Some(settings) => configured(settings, kind, &home),
            None => below(&home, &[default_name(kind)?]),
        };
        folder.filter(|folder| folder.as_path().is_dir())
    };
    let mut folders = vec![(StandardFolder::Home, home.clone())];
    for kind in StandardFolder::ALL {
        folders.extend(folder(kind).map(|folder| (kind, folder)));
    }
    folders
}

/// The value of a line such as `XDG_MUSIC_DIR="$HOME/Music"`. The format allows
/// only a path from the root or one that starts with `$HOME/`. The home folder
/// itself means that the user has no such folder.
fn configured(settings: &str, kind: StandardFolder, home: &AbsPath) -> Option<AbsPath> {
    let variable = format!("XDG_{}_DIR", xdg_name(kind)?);
    let value = settings.lines().rev().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        (name.trim() == variable).then_some(value.trim())
    })?;
    let value = value.strip_prefix('"')?.strip_suffix('"')?;
    // A backslash protects the character after it, as in a shell.
    let mut characters = value.chars();
    let mut plain = String::new();
    while let Some(character) = characters.next() {
        plain.push(if character == '\\' {
            characters.next()?
        } else {
            character
        });
    }
    let folder = match plain.strip_prefix("$HOME") {
        Some(rest) => AbsPath::parse(home.as_path().join(rest.trim_start_matches('/'))),
        None => AbsPath::parse(plain),
    };
    folder.ok().filter(|folder| folder != home)
}

fn xdg_name(kind: StandardFolder) -> Option<&'static str> {
    Some(match kind {
        StandardFolder::Home => return None,
        StandardFolder::Desktop => "DESKTOP",
        StandardFolder::Documents => "DOCUMENTS",
        StandardFolder::Downloads => "DOWNLOAD",
        StandardFolder::Music => "MUSIC",
        StandardFolder::Pictures => "PICTURES",
        StandardFolder::Videos => "VIDEOS",
    })
}

fn default_name(kind: StandardFolder) -> Option<&'static str> {
    Some(match kind {
        StandardFolder::Home => return None,
        StandardFolder::Desktop => "Desktop",
        StandardFolder::Documents => "Documents",
        StandardFolder::Downloads => "Downloads",
        StandardFolder::Music => "Music",
        StandardFolder::Pictures => "Pictures",
        StandardFolder::Videos if cfg!(target_os = "macos") => "Movies",
        StandardFolder::Videos => "Videos",
    })
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    #[test]
    fn configured_folders_are_found_and_switched_off_ones_are_not() {
        let settings = r#"
# comment
XDG_DESKTOP_DIR="$HOME/"
XDG_MUSIC_DIR="$HOME/Musik"
XDG_PICTURES_DIR="/data/my \"best\" pictures"
XDG_VIDEOS_DIR=broken
"#;
        let home = AbsPath::parse("/home/me").unwrap();
        let find = |kind| {
            let folder = configured(settings, kind, &home)?;
            Some(folder.as_path().to_str()?.to_owned())
        };
        assert_eq!(find(StandardFolder::Desktop), None);
        assert_eq!(find(StandardFolder::Music).unwrap(), "/home/me/Musik");
        assert_eq!(
            find(StandardFolder::Pictures).unwrap(),
            "/data/my \"best\" pictures"
        );
        assert_eq!(find(StandardFolder::Videos), None);
        assert_eq!(find(StandardFolder::Documents), None);
    }
}
