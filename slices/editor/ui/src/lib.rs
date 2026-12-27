//! Editing a text file.
//!
//! [`EditorView`] shows one file: the editor of the Kit, and a notice above it when
//! something needs a decision. It never replaces the text of the user, or a file on the
//! disk, without being asked. Markdown is shown as a page, and can be turned to its source.
//! A [`StatusLine`] tells about the text somewhere else.

mod actions;
mod editor_view;
mod pictures;

pub use actions::{EditText, GoToLine, Save, ToggleWrap, TurnPage, init, shortcuts};
pub use editor_view::{EditorEvent, EditorView, StatusLine, StatusParts};
pub use pictures::Pictures;
