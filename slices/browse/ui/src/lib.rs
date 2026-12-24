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
mod list;
mod path_bar;
mod shortcuts;
mod status;
mod toolbar;
mod typing;
mod words;

pub use actions::init;
pub use browse_view::BrowseView;
pub use event::BrowseEvent;
pub use shortcuts::shortcuts;
