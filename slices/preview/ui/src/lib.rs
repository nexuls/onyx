//! Pictures and previews of files for the views that show them.
//!
//! [`ThumbnailModel`] keeps the small pictures that were shown last. It does not know which
//! views there are: the app hands its pictures to them. [`GlanceView`] shows what is
//! chosen, beside the files: a picture to look at closely, or the beginning of a text.

mod actions;
mod glance_view;
mod maker;
mod picture_view;
mod thumbnails;

pub use actions::{TogglePreview, init, shortcuts};
pub use glance_view::GlanceView;
pub use thumbnails::{Found, ThumbnailModel, Wanted};
