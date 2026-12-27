//! [`CardBody`]: what the app puts on the card of the quick preview.

use gpui_kit::{AnyView, App, Entity, Window};

use crate::GlanceView;

/// Asked in every frame.
pub type IsTyping = Box<dyn Fn(&Window, &App) -> bool>;

/// What a card shows. The app hands it in, since a text needs the editor.
pub struct CardBody {
    /// Shows the file, and is told by the app which one.
    pub view: AnyView,
    /// Shows it if it is no text. The buttons for pictures act on that.
    pub glance: Entity<GlanceView>,
    /// Whether keys belong to a text now, so that none of them may be a command.
    pub is_typing: IsTyping,
}
