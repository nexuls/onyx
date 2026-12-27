//! Pictures of files for the views that show them.
//!
//! [`ThumbnailModel`] keeps the small ones that were shown last. It does not know which
//! views there are: the app hands its pictures to them.

mod thumbnails;

pub use thumbnails::{Found, ThumbnailModel, Wanted};
