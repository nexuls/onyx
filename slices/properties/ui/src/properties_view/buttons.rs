//! The end of the dialog: what to know before a change, and the buttons.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, div, px};
use onyx_ui::components::{Available as _, Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{PropertiesEvent, PropertiesView};
use crate::words;

impl PropertiesView {
    pub(super) fn buttons(&self, cx: &Context<Self>) -> Div {
        let palette = cx.strata().palette();
        // They are seen on every page, since the change is applied from every page.
        let warnings = self.draft.warnings().into_iter().map(|warning| {
            let icon = Icon::new(IconName::TriangleAlert).with_size(px(16.0));
            div()
                .flex()
                .items_center()
                .gap(space::SMALL)
                .text_sm()
                .child(icon.flex_none().text_color(palette.danger.hsla()))
                .child(words::warning(warning))
        });
        let cancel = word_button("cancel", "Cancel", Room::Open)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(PropertiesEvent::Closed)));
        let done = word_button("ok", "OK", Room::Open)
            .primary()
            .available(!self.is_typing(cx))
            .on_click(cx.listener(|view, _, _, cx| view.finish(cx)));
        div()
            .flex_none()
            .p(space::MEDIUM)
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .children(warnings)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(space::SMALL)
                    .child(cancel)
                    .child(done),
            )
    }
}
