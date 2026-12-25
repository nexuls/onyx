//! Paths in settings files.
//!
//! People read and edit these files, so a path is written as it is. JSON knows
//! only text, and a path may hold bytes that are none. Those paths are written
//! in percent encoding behind a mark that no absolute path begins with.

use onyx_core::{AbsPath, percent_decode, percent_encode};

const ENCODED: &str = "percent:";

/// The text for a path. [`path_from_text`] reads it back unchanged.
#[must_use]
pub fn path_to_text(path: &AbsPath) -> String {
    match path.as_path().to_str() {
        Some(text) => text.to_owned(),
        None => format!("{ENCODED}{}", percent_encode(path.as_path())),
    }
}

/// Reads such a text, or `None` if it is no absolute path of this system.
#[must_use]
pub fn path_from_text(text: &str) -> Option<AbsPath> {
    match text.strip_prefix(ENCODED) {
        Some(encoded) => AbsPath::parse(percent_decode(encoded)?).ok(),
        None => AbsPath::parse(text).ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_readable() {
        let path = AbsPath::parse(std::env::temp_dir().join("Müll 100%")).unwrap();
        let text = path_to_text(&path);
        assert!(text.ends_with("Müll 100%"), "{text}");
        assert_eq!(path_from_text(&text), Some(path));
        assert_eq!(path_from_text("docs"), None);
        assert_eq!(path_from_text("percent:%zz"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn names_that_are_no_text_survive() {
        use std::os::unix::ffi::OsStrExt as _;
        let path = AbsPath::parse(std::ffi::OsStr::from_bytes(b"/a \xff")).unwrap();
        assert_eq!(path_from_text(&path_to_text(&path)), Some(path));
    }
}
