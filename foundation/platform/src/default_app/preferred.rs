//! Which program shows the dialogs for files, as `xdg-desktop-portal` reads it from
//! `portals.conf`.
//!
//! Only one file counts: the first that it finds. So a file of the user hides that of the
//! system as a whole, and a new one has to begin as a copy.

use std::path::{Path, PathBuf};

use onyx_core::{AbsPath, EntryName};

use crate::folders::below;

const SECTION: &str = "[preferred]";
const KEY: &str = "org.freedesktop.impl.portal.FileChooser";
const OWN: &str = "onyx";

/// The settings that count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Preferred {
    /// The user has settings of their own.
    Users(AbsPath),
    /// Those of the system count.
    Systems {
        /// Where the user's would be.
        new: AbsPath,
        /// Where the others are, if there are any.
        from: Option<AbsPath>,
    },
}

/// Looks for it in the order of the portal.
pub(super) fn find(config: &AbsPath, names: &[String], system: &[PathBuf]) -> Option<Preferred> {
    let folder = below(config, &["xdg-desktop-portal"])?;
    if let Some(own) = first_in(folder.as_path(), names) {
        return Some(Preferred::Users(own));
    }
    let new = files(names).next()?;
    Some(Preferred::Systems {
        new: folder.join(&EntryName::parse(new).ok()?),
        from: of_system(names, system),
    })
}

pub(super) fn of_system(names: &[String], system: &[PathBuf]) -> Option<AbsPath> {
    let mut folders = system.iter().map(|it| it.join("xdg-desktop-portal"));
    folders.find_map(|folder| first_in(&folder, names))
}

fn first_in(folder: &Path, names: &[String]) -> Option<AbsPath> {
    let mut paths = files(names).map(|file| folder.join(file));
    let path = paths.find(|path| path.is_file())?;
    AbsPath::parse(path).ok()
}

fn files(names: &[String]) -> impl Iterator<Item = String> {
    let own = names.iter().map(|name| format!("{name}-portals.conf"));
    own.chain(["portals.conf".into()])
}

/// The text with Onyx for the dialogs. Whoever showed them before comes next.
#[must_use]
pub fn with_dialogs(text: &str) -> String {
    change(text, |now, usual| {
        let mut all = now.unwrap_or_else(|| usual.to_vec());
        all.retain(|name| name != OWN);
        all.insert(0, OWN.into());
        all
    })
}

/// The text without Onyx.
#[must_use]
pub fn without_dialogs(text: &str) -> String {
    change(text, |now, usual| {
        let mut all = now.unwrap_or_default();
        all.retain(|name| name != OWN);
        // The line was only there for Onyx.
        if all == usual { Vec::new() } else { all }
    })
}

/// Changes who shows the dialogs. It gets who does now, and who does everything that has no
/// line of its own. Without anybody there is no line.
fn change(
    text: &str,
    change: impl FnOnce(Option<Vec<String>>, &[String]) -> Vec<String>,
) -> String {
    let names = |value: &str| -> Vec<String> {
        let names = value.split(';').map(str::trim);
        names
            .filter(|name| !name.is_empty())
            .map(ToOwned::to_owned)
            .collect()
    };
    let mut lines: Vec<String> = text.lines().map(ToOwned::to_owned).collect();
    let (mut now, mut usual) = (None, Vec::new());
    // Where the line goes: where it was, or to the top of the section.
    let (mut place, mut inside, mut at) = (None, false, 0);
    while at < lines.len() {
        let line = lines[at].trim();
        if line.starts_with('[') {
            inside = line == SECTION;
            if inside && place.is_none() {
                place = Some(at + 1);
            }
        } else if inside && let Some((key, value)) = line.split_once('=') {
            if key.trim() == "default" {
                usual = names(value);
            } else if key.trim() == KEY {
                now = Some(names(value));
                place = Some(at);
                lines.remove(at);
                continue;
            }
        }
        at += 1;
    }
    let all = change(now, &usual);
    if !all.is_empty() {
        let line = format!("{KEY}={};", all.join(";"));
        if let Some(place) = place {
            lines.insert(place, line);
        } else {
            lines.extend([SECTION.to_owned(), line]);
        }
    }
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_showed_the_dialogs_comes_next() {
        let before = "# mine\n[preferred]\ndefault=gtk\norg.a.ScreenCast=gnome\n";
        let after =
            format!("# mine\n[preferred]\n{KEY}=onyx;gtk;\ndefault=gtk\norg.a.ScreenCast=gnome\n");
        assert_eq!(with_dialogs(before), after);
        assert_eq!(with_dialogs(&after), after);
        assert_eq!(without_dialogs(&after), before);
    }

    #[test]
    fn a_line_of_the_user_stays() {
        let before = format!("[preferred]\ndefault=gtk\n{KEY}=kde;\n");
        let after = with_dialogs(&before);
        assert_eq!(
            after,
            format!("[preferred]\ndefault=gtk\n{KEY}=onyx;kde;\n")
        );
        assert_eq!(without_dialogs(&after), before);
    }

    #[test]
    fn without_any_settings_there_is_a_new_section() {
        assert_eq!(with_dialogs(""), format!("[preferred]\n{KEY}=onyx;\n"));
        assert_eq!(without_dialogs(&with_dialogs("")), "[preferred]\n");
    }

    #[cfg(unix)]
    #[allow(
        clippy::disallowed_methods,
        reason = "writes only below its temporary folder"
    )]
    #[test]
    fn the_first_file_counts() {
        let folder = tempfile::tempdir().unwrap();
        let path = |name: &str| AbsPath::parse(folder.path().join(name)).unwrap();
        for folder in ["own/xdg-desktop-portal", "one/xdg-desktop-portal"] {
            std::fs::create_dir_all(path(folder).as_path()).unwrap();
        }
        let write = |name| std::fs::File::create(path(name).as_path()).unwrap();
        let look = || {
            let names = ["niri".to_owned(), "gnome".to_owned()];
            let system = [path("none"), path("one")].map(|it| it.as_path().to_path_buf());
            find(&path("own"), &names, &system).unwrap()
        };
        let new = path("own/xdg-desktop-portal/niri-portals.conf");
        let from = None;
        assert_eq!(look(), Preferred::Systems { new, from });
        write("one/xdg-desktop-portal/portals.conf");
        write("one/xdg-desktop-portal/gnome-portals.conf");
        let new = path("own/xdg-desktop-portal/niri-portals.conf");
        let from = Some(path("one/xdg-desktop-portal/gnome-portals.conf"));
        assert_eq!(look(), Preferred::Systems { new, from });
        write("own/xdg-desktop-portal/portals.conf");
        let own = path("own/xdg-desktop-portal/portals.conf");
        assert_eq!(look(), Preferred::Users(own));
    }
}
