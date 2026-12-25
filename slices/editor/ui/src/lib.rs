//! Editing a text file.
//!
//! [`EditorView`] shows one file: the editor of the Kit, a line about the file
//! below it, and a notice above it when something needs a decision. It never
//! replaces the text of the user, or a file on the disk, without being asked.

mod actions;
mod editor_view;

pub use actions::{EditText, GoToLine, Save, ToggleWrap, init, shortcuts};
pub use editor_view::{EditorEvent, EditorView};
