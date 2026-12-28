//! Tells when a preview is complete, for tests and for whoever waits for one.

use gpui_kit::App;

use super::{GlanceView, Shown};

impl GlanceView {
    /// Whether everything that was asked for is on screen.
    #[must_use]
    pub fn is_settled(&self, cx: &App) -> bool {
        let is_there = match &self.shown {
            Shown::Bytes(bytes) => bytes.read(cx).is_settled(),
            Shown::Waiting(_) => false,
            Shown::Nothing
            // It draws its pages by itself, and has to be on screen for that.
            | Shown::Document(_)
            | Shown::Locked(_)
            | Shown::Office(_)
            | Shown::Table(_)
            | Shown::Prose(_)
            | Shown::Picture(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Icon { .. } => true,
        };
        is_there && self.coming.is_none()
    }

    /// The same, and also the pages of a document that are in sight are drawn.
    #[must_use]
    pub fn is_drawn(&self, cx: &App) -> bool {
        let is_there = match &self.shown {
            Shown::Document(document) => {
                let document = document.read(cx);
                let speaker = document.speaker();
                document.is_settled() && speaker.is_none_or(|it| it.read(cx).is_settled(cx))
            }
            Shown::Office(office) => !office.read(cx).is_busy(),
            Shown::Waiting(_) => false,
            Shown::Nothing
            | Shown::Locked(_)
            | Shown::Table(_)
            | Shown::Prose(_)
            | Shown::Picture(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Bytes(_)
            | Shown::Icon { .. } => true,
        };
        is_there && self.is_settled(cx)
    }
}
