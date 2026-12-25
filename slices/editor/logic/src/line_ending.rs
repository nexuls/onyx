//! [`LineEnding`]: what stands at the end of each line.

use std::borrow::Cow;

/// The line endings of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    /// One character, as on Linux and macOS.
    Lf,
    /// Two characters, as on Windows.
    CrLf,
    /// Some of both. The text then keeps them as they are, and new lines get one
    /// character.
    Mixed,
}

impl LineEnding {
    /// How it is usually called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::CrLf => "CRLF",
            Self::Mixed => "LF and CRLF",
        }
    }

    pub(crate) fn of(text: &str) -> Self {
        let two = text.matches("\r\n").count();
        let all = text.matches('\n').count();
        match two {
            0 => Self::Lf,
            _ if two == all => Self::CrLf,
            _ => Self::Mixed,
        }
    }

    /// The text as it is edited, with one character for each ending.
    pub(crate) fn remove(self, text: String) -> String {
        match self {
            Self::CrLf => text.replace("\r\n", "\n"),
            Self::Lf | Self::Mixed => text,
        }
    }

    /// The text as it is stored. Pasted lines get the endings of the others.
    pub(crate) fn insert(self, text: &str) -> Cow<'_, str> {
        match self {
            Self::Lf if text.contains("\r\n") => text.replace("\r\n", "\n").into(),
            Self::CrLf => text.replace("\r\n", "\n").replace('\n', "\r\n").into(),
            Self::Lf | Self::Mixed => text.into(),
        }
    }
}
