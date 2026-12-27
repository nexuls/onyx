//! The dialog that shows everything about files, and changes who may use them.
//!
//! [`PropertiesView`] reads the facts, adds up folders and compares checksums. It changes
//! no file: the app hears a [`PropertiesEvent`] and starts a job, which can be undone.
//! The same pages can be [beside](PropertiesView::beside) the files, without the frame of
//! the dialog.

mod actions;
mod detail_words;
mod overview;
mod properties_view;
mod reading;
mod words;

pub use actions::{ShowProperties, init, shortcuts};
pub use overview::overview;
pub use properties_view::{Page, PropertiesEvent, PropertiesView};
