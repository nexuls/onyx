//! [`NewName`]: a name the user typed for something about to be created.
//!
//! What counts as legal depends on the target volume, not on the system Onyx
//! runs on: a USB drive formatted as FAT has Windows rules on Linux too. The
//! caller therefore passes the [`NameRules`] of the target.
//!
//! Each error says exactly what is wrong, so the interface can explain it while
//! the user is still typing.

use crate::EntryName;

/// The longest name, in bytes on Unix and in UTF-16 units on Windows.
const MAX_LENGTH: usize = 255;

/// Device names Windows reserves, with or without an extension.
const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// Which naming rules the target volume follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameRules {
    /// ext4, Btrfs, APFS and similar.
    Unix,
    /// NTFS, exFAT, FAT and Windows shares.
    Windows,
}

impl NameRules {
    /// The rules of the volumes that this system usually has. Another volume may
    /// still refuse a name.
    #[must_use]
    pub const fn of_this_system() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Unix
        }
    }
}

/// A name that may be created on a volume with the rules it was parsed for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewName(EntryName);

/// Why a typed name was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NewNameError {
    /// Nothing was typed.
    #[error("the name is empty")]
    Empty,
    /// `.` and `..` already mean "this folder" and "the parent folder".
    #[error("the name is reserved for folder navigation")]
    Navigation,
    /// The volume does not allow this character in names.
    #[error("the name contains {0:?}, which is not allowed")]
    Forbidden(char),
    /// Windows uses this name for a device.
    #[error("the name is reserved by Windows")]
    Reserved,
    /// Windows drops a final dot or space, which would create another name.
    #[error("the name ends with a dot or a space")]
    TrailingDotOrSpace,
    /// The name is longer than the volume can store.
    #[error("the name is longer than {MAX_LENGTH} units")]
    TooLong,
}

impl NewName {
    /// Parses a typed name against the rules of the target volume.
    ///
    /// # Errors
    ///
    /// Returns the first rule the name breaks.
    pub fn parse(text: &str, rules: NameRules) -> Result<Self, NewNameError> {
        match text {
            "" => return Err(NewNameError::Empty),
            "." | ".." => return Err(NewNameError::Navigation),
            _ => {}
        }
        if let Some(c) = text.chars().find(|&c| is_forbidden(c, rules)) {
            return Err(NewNameError::Forbidden(c));
        }
        let length = match rules {
            NameRules::Unix => text.len(),
            NameRules::Windows => text.encode_utf16().count(),
        };
        if length > MAX_LENGTH {
            return Err(NewNameError::TooLong);
        }
        if rules == NameRules::Windows {
            if text.ends_with(['.', ' ']) {
                return Err(NewNameError::TrailingDotOrSpace);
            }
            if is_reserved(text) {
                return Err(NewNameError::Reserved);
            }
        }
        // The rules above leave a single component on this system. If a future
        // change breaks that, the separator is still reported, not accepted.
        EntryName::parse(text)
            .map(Self)
            .map_err(|_| NewNameError::Forbidden(std::path::MAIN_SEPARATOR))
    }

    /// The name, for building the path of the new entry.
    #[must_use]
    pub fn as_entry_name(&self) -> &EntryName {
        &self.0
    }
}

fn is_forbidden(c: char, rules: NameRules) -> bool {
    match rules {
        NameRules::Unix => matches!(c, '/' | '\0') || std::path::is_separator(c),
        NameRules::Windows => {
            c < ' ' || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        }
    }
}

/// Whether Windows treats the name as a device: `NUL`, `nul.txt`, `COM1`.
fn is_reserved(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end()
        .to_ascii_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|port| {
        stem.strip_prefix(port).is_some_and(|digit| {
            // Windows also accepts the superscript digits as port numbers.
            matches!(
                digit,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    });
    numbered || RESERVED.contains(&stem.as_str())
}

#[cfg(test)]
mod tests {
    use NameRules::{Unix, Windows};

    use super::*;

    fn error(text: &str, rules: NameRules) -> NewNameError {
        NewName::parse(text, rules).unwrap_err()
    }

    #[test]
    fn ordinary_names_are_legal_everywhere() {
        for name in [
            "notes.txt",
            ".config",
            "a b",
            "日本",
            "console",
            "com10",
            "nullable.rs",
        ] {
            assert!(NewName::parse(name, Unix).is_ok(), "{name}");
            assert!(NewName::parse(name, Windows).is_ok(), "{name}");
        }
    }

    #[test]
    fn names_that_mean_something_else_are_refused() {
        assert_eq!(error("", Unix), NewNameError::Empty);
        assert_eq!(error("..", Unix), NewNameError::Navigation);
        assert_eq!(error("a/b", Unix), NewNameError::Forbidden('/'));
    }

    #[test]
    fn windows_volumes_are_stricter() {
        assert_eq!(error("what?", Windows), NewNameError::Forbidden('?'));
        assert_eq!(error("end.", Windows), NewNameError::TrailingDotOrSpace);
        for name in ["NUL", "nul.txt", "Com1", "lpt9.log", "aux .txt"] {
            assert_eq!(error(name, Windows), NewNameError::Reserved, "{name}");
            assert!(NewName::parse(name, Unix).is_ok(), "{name}");
        }
    }

    #[test]
    fn length_is_measured_in_the_units_of_the_volume() {
        // Each of these characters is three bytes but one UTF-16 unit.
        let name = "日".repeat(100);
        assert_eq!(error(&name, Unix), NewNameError::TooLong);
        assert!(NewName::parse(&name, Windows).is_ok());
        assert!(NewName::parse(&"a".repeat(255), Unix).is_ok());
        assert_eq!(error(&"a".repeat(256), Unix), NewNameError::TooLong);
    }
}
