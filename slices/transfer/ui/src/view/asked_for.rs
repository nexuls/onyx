//! The questions that are only asked because the user wants them in the settings. None of
//! the answers loses anything.

use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, div};
use onyx_transfer::Intent;
use onyx_ui::components::{Room, word_button};

use super::TransferView;
use super::question::{body, buttons};
use crate::TransferModel;

impl TransferView {
    pub(super) fn throw_away(&self, names: Vec<String>, cx: &Context<Self>) -> AnyElement {
        let yes = word_button("confirm", "Move to the trash", Room::Open)
            .primary()
            .track_focus(&self.answer)
            .on_click(cx.listener(|view, _, _, cx| {
                view.model.update(cx, TransferModel::confirm);
            }));
        body()
            .children((!names.is_empty()).then(|| {
                let names = names.into_iter().map(|name| div().truncate().child(name));
                div().flex().flex_col().children(names)
            }))
            .child(
                buttons()
                    .child(div().flex_1())
                    .child(Self::stop_button("Cancel", cx))
                    .child(yes),
            )
            .into_any_element()
    }

    pub(super) fn bring(&self, cx: &Context<Self>) -> AnyElement {
        let answer = |id: &'static str, label: &'static str, intent: Intent| {
            word_button(id, label, Room::Open).on_click(cx.listener(move |view, _, _, cx| {
                view.model
                    .update(cx, |model, cx| model.bring_dropped(intent, cx));
            }))
        };
        let copy = answer("copy", "Copy", Intent::Copy);
        body()
            .child(
                buttons()
                    .child(div().flex_1())
                    .child(Self::stop_button("Cancel", cx))
                    .child(answer("move", "Move", Intent::Move))
                    // It leaves everything where it is.
                    .child(copy.primary().track_focus(&self.answer)),
            )
            .into_any_element()
    }
}
