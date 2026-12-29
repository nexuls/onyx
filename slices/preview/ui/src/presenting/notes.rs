//! What the speaker wrote for the slide that is on (PRV-15).

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Role, SharedString, div, px, relative};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::talk_view::TalkView;

const NOTHING: &str = "No notes for this slide";

impl TalkView {
    /// `None` for a document without any notes, which needs no empty place for them.
    pub(super) fn notes(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let palette = cx.strata().palette();
        let talk = self.talk.read(cx);
        let slide = talk.slide();
        let note = SharedString::from(talk.deck.note(slide)?.to_owned());
        let page = div()
            // Each begins at its top.
            .id(("notes", slide))
            .role(Role::Note)
            .aria_label(if note.is_empty() {
                NOTHING.into()
            } else {
                note.clone()
            })
            .test_support()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        let page = if note.is_empty() {
            let words = div().text_color(palette.muted.hsla());
            page.child(words.child(NOTHING))
        } else {
            // Has to be read from some distance.
            page.text_size(px(18.0))
                .line_height(relative(1.45))
                .child(note)
        };
        // Others name the notes themselves when they put something above them.
        let is_named = talk.shared.panel.is_some();
        let title = div()
            .flex_none()
            .text_size(text::SMALL)
            .text_color(palette.muted.hsla())
            .child("Notes");
        Some(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .gap(space::SMALL)
                .children((!is_named).then_some(title))
                .child(page),
        )
    }
}
