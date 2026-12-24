//! [`EntryName`]: the name of something that exists on disk.
//!
//! The operating system may hold names that are not valid UTF-8, or that we
//! would never let a user create. Onyx must still show, rename and delete them,
//! so this type keeps the exact original and accepts any single component.
//! Names typed by the user are parsed more strictly, as [`NewName`].
//!
//! Text for the screen comes from [`EntryName::display`]. It is deliberately
//! not a `String`: the text can lose information, so turning it back into a
//! path could point at the wrong file.
//!
//! [`NewName`]: crate::NewName

use std::ffi::{OsStr, OsString};
use std::fmt::{self, Write as _};
use std::path::{Component, Path};

/// One path component, exactly as the operating system spells it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntryName(OsString);

/// The value was not a single ordinary path component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a single file or folder name")]
pub struct EntryNameError;

impl EntryName {
    /// Parses one path component.
    ///
    /// # Errors
    ///
    /// Fails for an empty name, `.`, `..`, or anything holding a separator or
    /// NUL.
    pub fn parse(name: impl AsRef<OsStr>) -> Result<Self, EntryNameError> {
        let name = name.as_ref();
        let mut components = Path::new(name).components();
        // Comparing with the whole input catches what `components` tidies away,
        // such as the trailing slash in "docs/".
        match (components.next(), components.next()) {
            (Some(Component::Normal(only)), None)
                if only == name && !name.as_encoded_bytes().contains(&0) =>
            {
                Ok(Self(name.to_os_string()))
            }
            _ => Err(EntryNameError),
        }
    }

    /// The exact name, for passing to the operating system.
    #[must_use]
    pub fn as_os_str(&self) -> &OsStr {
        &self.0
    }

    /// The name as text for the screen.
    #[must_use]
    pub fn display(&self) -> DisplayName<'_> {
        DisplayName(&self.0)
    }
}

/// A name formatted for people. Bytes that are not text appear as `�`.
#[derive(Clone, Copy, Debug)]
pub struct DisplayName<'a>(&'a OsStr);

impl fmt::Display for DisplayName<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for c in self.0.to_string_lossy().chars() {
            // A line break would break the row. Direction overrides can make
            // "gpj.exe" read as "exe.jpg", a known way to disguise programs.
            let unsafe_to_show =
                c.is_control() || matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
            f.write_char(if unsafe_to_show {
                char::REPLACEMENT_CHARACTER
            } else {
                c
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_names_are_kept_exactly() {
        for name in ["a", ".hidden", "...", "with space ", "naïve.txt", "日本"] {
            assert_eq!(EntryName::parse(name).unwrap().as_os_str(), name);
        }
    }

    #[test]
    fn anything_but_a_single_component_is_refused() {
        for name in ["", ".", "..", "/", "a/b", "a/", "/a", "a\0b"] {
            assert_eq!(EntryName::parse(name), Err(EntryNameError), "{name:?}");
        }
    }

    #[test]
    fn misleading_characters_are_not_displayed() {
        let name = EntryName::parse("photo\u{202E}gpj.exe\n").unwrap();
        assert_eq!(name.display().to_string(), "photo\u{FFFD}gpj.exe\u{FFFD}");
    }

    #[cfg(unix)]
    mod unix {
        use std::os::unix::ffi::OsStrExt as _;

        use proptest::prelude::*;

        use super::*;

        #[test]
        fn names_that_are_not_utf8_survive() {
            let raw = OsStr::from_bytes(b"caf\xE9");
            let name = EntryName::parse(raw).unwrap();
            assert_eq!(name.as_os_str(), raw);
            assert_eq!(name.display().to_string(), "caf\u{FFFD}");
        }

        proptest! {
            #[test]
            fn any_name_a_disk_can_hold_is_accepted(
                bytes in prop::collection::vec(any::<u8>(), 1..255)
            ) {
                let legal = !bytes.iter().any(|b| matches!(b, 0 | b'/'))
                    && bytes != b"." && bytes != b"..";
                let parsed = EntryName::parse(OsStr::from_bytes(&bytes));
                prop_assert_eq!(parsed.is_ok(), legal);
            }
        }
    }
}
