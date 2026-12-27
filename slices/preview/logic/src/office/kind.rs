//! [`Kind`]: what an office document is, by its name and its first bytes.
//!
//! Both have to fit. `LibreOffice` makes pages of anything, also of what is no document, and
//! the first bytes alone are those of every archive.

use onyx_core::AbsPath;

/// Each with the endings of its files.
const ENDINGS: [(Family, &[&str]); 3] = [
    (
        Family::Slides,
        &[
            "pptx", "ppt", "odp", "pptm", "pps", "ppsx", "ppsm", "potx", "potm", "otp",
        ],
    ),
    (
        Family::Tables,
        &["xlsx", "xls", "ods", "xlsm", "xlsb", "xltx", "xltm", "ots"],
    ),
    (
        Family::Text,
        &["docx", "doc", "odt", "docm", "dotx", "dotm", "ott", "rtf"],
    ),
];

/// Of the newer formats, which are ZIP archives.
pub(crate) const PACKAGE: &[u8] = b"PK\x03\x04";

/// Of the older ones.
const COMPOUND: &[u8] = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Slides,
    Tables,
    /// The same on sheets of paper.
    LongTables,
    Text,
}

/// What sort of document it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kind {
    family: Family,
    ending: &'static str,
}

impl Kind {
    /// `None` if it is no office document. `start` are its first bytes.
    pub(crate) fn of(path: &AbsPath, start: &[u8]) -> Option<Self> {
        let kind = Self::named(path)?;
        let fits = start.starts_with(PACKAGE)
            || start.starts_with(COMPOUND)
            || (kind.ending == "rtf" && start.starts_with(b"{\\rtf"));
        fits.then_some(kind)
    }

    fn named(path: &AbsPath) -> Option<Self> {
        let ending = path.as_path().extension()?;
        ENDINGS.iter().find_map(|(family, endings)| {
            let known = endings.iter().find(|it| ending.eq_ignore_ascii_case(it))?;
            Some(Self {
                family: *family,
                ending: known,
            })
        })
    }

    /// Tells `LibreOffice` what it gets.
    pub(super) const fn ending(self) -> &'static str {
        self.ending
    }

    /// Whether it is a text that Onyx can read itself. Older ones are not archives.
    pub(crate) fn is_prose(self, start: &[u8]) -> bool {
        self.family == Family::Text && start.starts_with(PACKAGE)
    }

    /// Whether somebody presents it.
    pub(crate) fn has_notes(self) -> bool {
        self.family == Family::Slides
    }

    /// Whether it has cells instead of pages.
    pub(crate) fn is_table(self) -> bool {
        matches!(self.family, Family::Tables | Family::LongTables)
    }

    /// The same for a table that is too long for one page, if it is a table.
    pub(crate) const fn on_paper(self) -> Option<Self> {
        match self.family {
            Family::Tables => Some(Self {
                family: Family::LongTables,
                ending: self.ending,
            }),
            Family::Slides | Family::LongTables | Family::Text => None,
        }
    }

    /// What `LibreOffice` shall make of it.
    pub(super) const fn filter(self) -> &'static str {
        match self.family {
            Family::Slides | Family::LongTables | Family::Text => "pdf",
            // Sheets of paper would cut a wide table into pieces.
            Family::Tables => {
                r#"pdf:calc_pdf_Export:{"SinglePageSheets":{"type":"boolean","value":"true"}}"#
            }
        }
    }
}

/// Whether the name promises one. Cheap enough for every frame.
pub(crate) fn is_named_office(path: &AbsPath) -> bool {
    Kind::named(path).is_some()
}
