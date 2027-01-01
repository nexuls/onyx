//! [`free_name`]: what a file from the web is called on this computer.
//!
//! The wish comes from a website, so only its last part counts, and nothing in it may hide the
//! file or lead elsewhere.

use std::path::{Path, PathBuf};

/// A name in `folder` that nothing has yet. Blocks. Something may take it until it is used, so
/// whoever uses it must not overwrite.
#[must_use]
pub fn free_name(folder: &Path, wish: &str) -> PathBuf {
    let plain: String = wish.chars().filter(|it| !it.is_control()).collect();
    let name = plain.rsplit(['/', '\\']).next().unwrap_or_default();
    // A name that begins with a dot would be hidden from the user.
    let name = match name.trim_start_matches('.').trim() {
        "" => "download",
        name => name,
    };
    let (stem, ending) = match name.rsplit_once('.') {
        Some((stem, ending)) if !stem.is_empty() => (stem, format!(".{ending}")),
        _ => (name, String::new()),
    };
    let first = folder.join(name);
    if first.symlink_metadata().is_err() {
        return first;
    }
    let others = (2..).map(|number| folder.join(format!("{stem} ({number}){ending}")));
    let mut free = others.filter(|file| file.symlink_metadata().is_err());
    free.next().unwrap_or(first)
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "it writes only into a temporary folder"
)]
mod tests {
    use super::*;

    #[test]
    fn files_from_the_web_get_harmless_names_that_are_free() {
        let place = tempfile::tempdir().unwrap();
        for name in ["a.zip", "a (2).zip", "b"] {
            std::fs::write(place.path().join(name), "").unwrap();
        }
        for (wish, name) in [
            ("new.zip", "new.zip"),
            ("a.zip", "a (3).zip"),
            ("b", "b (2)"),
            ("../../a/c.txt", "c.txt"),
            ("..\\d.txt", "d.txt"),
            (".bashrc", "bashrc"),
            ("..", "download"),
            ("", "download"),
            ("e\nf", "ef"),
        ] {
            assert_eq!(
                free_name(place.path(), wish),
                place.path().join(name),
                "{wish:?}"
            );
        }
    }
}
