//! [`Loader`]: says that something is on its way, in the place where it will be.
//!
//! Views show it at once, so that nobody sees something old and takes it for the answer.
//! It fades in after a moment: most things are there sooner, and would only make it flicker.

use std::time::Duration;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::prelude::*;
use gpui_kit::{
    Animation, AnimationExt as _, App, ElementId, IntoElement, RenderOnce, Role, SharedString,
    Window, div,
};

use crate::tokens::{space, text};
use crate::{ActiveStrata as _, ToHsla as _};

/// From nothing to all of it.
const COMES: Duration = Duration::from_millis(300);
/// It cannot be seen for this part of the time.
const UNSEEN: f32 = 0.4;

/// A turning wheel in the middle of all the room there is.
#[derive(IntoElement)]
pub struct Loader {
    id: ElementId,
    words: Option<SharedString>,
}

impl Loader {
    /// Waits for one thing. With another `id` it is about something else, and fades in anew.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            words: None,
        }
    }

    /// Says what takes so long.
    #[must_use]
    pub fn words(mut self, words: impl Into<SharedString>) -> Self {
        self.words = Some(words.into());
        self
    }
}

impl RenderOnce for Loader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let muted = cx.strata().palette().muted.hsla();
        let label = self.words.clone().unwrap_or_else(|| "Loading".into());
        div()
            .id("loader")
            .role(Role::Status)
            .aria_label(label)
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::SMALL)
            .text_size(text::SMALL)
            .text_color(muted)
            .child(Spinner::new().small().color(muted))
            .children(self.words)
            .with_animation(self.id, Animation::new(COMES), |loader, part| {
                loader.opacity(((part - UNSEEN) / (1.0 - UNSEEN)).clamp(0.0, 1.0))
            })
    }
}
