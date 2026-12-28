//! Text files: opening them, and saving them in the form they had.
//!
//! A [`Document`] is a file that is certainly text, and its [`Form`] says how
//! that text is stored: its [`Encoding`] and its [`LineEnding`]. Whatever could
//! not be written back byte for byte is never offered for editing. [`FileWatch`]
//! notices when another program touches the file, and [`language`] guesses what
//! it is written in, as [`Indent`] does for its indentation. [`opens_as_text`]
//! tells which files belong here at all. What a Markdown text points to is a [`Link`] or a
//! [`PictureSource`], and [`ThemedPictures`] are those that suit a dark or light [`Ground`].
//!
//! The text itself is changed in the interface, which has an editor for that.

mod document;
mod encoding;
mod form;
mod indent;
mod language;
mod line_ending;
mod markdown;
mod settings;
mod sniff;
mod themed;
mod tidy;
mod watch;

pub use document::{Document, OnDisk, OpenError, SaveError, Saving, save};
pub use encoding::Encoding;
pub use form::{Form, NotText, Unwritable};
pub use indent::Indent;
pub use language::language;
pub use line_ending::LineEnding;
pub use markdown::{Link, PictureSource, find_heading, is_markdown};
pub use onyx_fs::Seen;
pub use settings::{Autosave, MarkdownSide, Settings, WebPictures};
pub use sniff::opens_as_text;
pub use themed::{Ground, ThemedPictures};
pub use tidy::{Tidy, tidied};
pub use watch::FileWatch;
