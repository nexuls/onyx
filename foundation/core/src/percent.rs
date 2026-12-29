//! Percent encoding, which puts any path into plain ASCII text.
//!
//! Clipboards and the trash of Linux describe files this way. Both have to keep
//! names that are not valid text, so this works on the bytes of a path.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Writes a path with `%20` and the like. Separators stay as they are.
#[must_use]
pub fn percent_encode(path: &Path) -> String {
    let mut text = String::new();
    for &byte in path.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            text.push(byte.into());
        } else {
            // Writing to a string cannot fail.
            let _ = write!(text, "%{byte:02X}");
        }
    }
    text
}

/// Reads such a text back. Returns `None` for text that nothing would write, or
/// that is no path on this system.
#[must_use]
pub fn percent_decode(text: &str) -> Option<PathBuf> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let digit = |at: usize| char::from(*rest.get(at)?).to_digit(16);
        let value = digit(0)? * 16 + digit(1)?;
        bytes.push(u8::try_from(value).ok()?);
        rest = &rest[2..];
    }
    to_os_string(bytes).map(PathBuf::from)
}

#[cfg(unix)]
#[allow(clippy::unnecessary_wraps, reason = "other systems do refuse names")]
fn to_os_string(bytes: Vec<u8>) -> Option<OsString> {
    use std::os::unix::ffi::OsStringExt as _;
    Some(OsString::from_vec(bytes))
}

#[cfg(not(unix))]
fn to_os_string(bytes: Vec<u8>) -> Option<OsString> {
    String::from_utf8(bytes).ok().map(OsString::from)
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn special_characters_are_written_as_numbers() {
        let text = percent_encode(Path::new("/home/a b/100%.txt"));
        assert_eq!(text, "/home/a%20b/100%25.txt");
    }

    #[test]
    fn broken_text_is_refused() {
        for text in ["%", "a%2", "%zz", "%+1"] {
            assert_eq!(percent_decode(text), None, "{text}");
        }
    }

    #[cfg(unix)]
    proptest! {
        #[test]
        fn every_name_survives(bytes: Vec<u8>) {
            let path = PathBuf::from(to_os_string(bytes).unwrap());
            let text = percent_encode(&path);
            prop_assert!(text.is_ascii());
            prop_assert_eq!(percent_decode(&text), Some(path));
        }
    }
}
