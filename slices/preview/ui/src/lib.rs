//! Pictures and previews of files for the views that show them.
//!
//! [`ThumbnailModel`] keeps the small pictures that were shown last. It does not know which
//! views there are: the app hands its pictures to them. [`GlanceView`] shows what is
//! chosen, beside the files: a picture to look at closely, the pages of a document, the cells of
//! a table, or the beginning of a text.
//! [`ViewerView`] puts a frame around that, for a tab and for the quick preview.

mod actions;
mod bytes_view;
mod document_view;
mod glance_view;
mod locked_view;
mod maker;
mod office_view;
mod picture_view;
mod presenting;
mod prose_view;
mod sheets;
mod table_view;
mod thumbnails;
mod turning;
mod viewer_view;

pub use actions::{TogglePreview, init, shortcuts};
pub use glance_view::{GlanceEvent, GlanceView};
pub use presenting::{
    Brush, GuestStand, GuestTalk, Lasers, PanelPlace, Stand, TalkHandle, TalkNews, TalkNow,
    TalkStep, Touch, follow_talk, show_speaker_view, talk_now,
};
pub use thumbnails::{Found, ThumbnailModel, Wanted};
pub use viewer_view::{CardBody, IsTyping, Looked, Step, ViewerEvent, ViewerTool, ViewerView};
