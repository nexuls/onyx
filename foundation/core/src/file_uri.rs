//! Files as addresses: `file:///home/a%20b`, which programs hand to each other.
//!
//! Clipboards, desktops and dialogs all use this form, because it can hold every name,
//! also one that is no text.

use crate::{AbsPath, percent_decode, percent_encode};

const SCHEME: &str = "file://";

/// Writes a path as an address.
#[must_use]
pub fn file_uri(path: &AbsPath) -> String {
    let path = percent_encode(path.as_path());
    // `C:\a` has no slash in front.
    let slash = if path.starts_with('/') { "" } else { "/" };
    format!("{SCHEME}{slash}{path}")
}

/// Reads such an address. Only files of this computer have a path, so there is none for
/// those elsewhere, nor for other kinds of addresses.
#[must_use]
pub fn parse_file_uri(uri: &str) -> Option<AbsPath> {
    let rest = strip_scheme(uri, SCHEME)?;
    local_path(rest.strip_prefix("localhost").unwrap_or(rest))
}

/// Schemes are the same in any case.
pub(crate) fn strip_scheme<'a>(uri: &'a str, scheme: &str) -> Option<&'a str> {
    let (start, rest) = uri.split_at_checked(scheme.len())?;
    start.eq_ignore_ascii_case(scheme).then_some(rest)
}

/// The path after the name of the computer, which has to be gone by now.
pub(crate) fn local_path(path: &str) -> Option<AbsPath> {
    if !path.starts_with('/') {
        return None;
    }
    // On Windows the slash stands before the drive.
    let path = if cfg!(windows) { &path[1..] } else { path };
    AbsPath::parse(percent_decode(path)?).ok()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn every_name_survives() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt as _;

        for name in [&b"/a b/%41#?.txt"[..], b"/new\nline", b"/no \xff text"] {
            let path = AbsPath::parse(OsStr::from_bytes(name)).unwrap();
            assert_eq!(parse_file_uri(&file_uri(&path)), Some(path));
        }
    }

    #[test]
    fn files_elsewhere_have_no_path() {
        for uri in ["file://host/a", "sftp://host/a", "file:", "", "/a", "ü"] {
            assert_eq!(parse_file_uri(uri), None, "{uri}");
        }
        let here = Some(AbsPath::parse("/a").unwrap());
        assert_eq!(parse_file_uri("FILE://localhost/a"), here);
    }
}
