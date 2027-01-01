//! The view of one folder: path bar, list, and every state between.
//!
//! [`BrowseView`] draws what an [`onyx_browse::Feed`] publishes, and turns keys
//! and clicks into calls on the logic. It never touches the disk itself. What
//! concerns the rest of the app, such as opening a file, leaves as a
//! [`BrowseEvent`].

mod actions;
mod browse_view;
mod entries;
mod event;
mod grid;
mod header;
mod list;
mod path_bar;
mod pictures;
mod shortcuts;
mod status;
mod toolbar;
mod typing;
mod words;

/// Key contexts of the list and of the whole view, for the keys of other slices.
pub use actions::{LIST as LIST_KEYS, VIEW as VIEW_KEYS};
pub use actions::{Open, OpenInNewTab, QuickPreview, Refresh, Rename, SelectAll, init};
pub use browse_view::{Begun, BrowseView, Picking};
pub use event::{BrowseEvent, Means};
pub use pictures::{PictureFound, PictureWanted, Pictures};
pub use shortcuts::shortcuts;
pub use toolbar::{Tool, ToolPlace};
