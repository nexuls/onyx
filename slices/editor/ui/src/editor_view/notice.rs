//! [`Notice`]: something the user has to know or to decide, above the text.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Role, SharedString, div, px};
use onyx_editor::Unwritable;
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::EditorView;

/// Only one at a time: the latest matters.
pub(super) enum Notice {
    /// Another program wrote to the file, and the text here was changed too.
    Changed,
    /// The file was deleted or moved.
    Gone,
    /// The encoding of the file lacks a character.
    Unwritable(Unwritable),
    /// Another program changed the file to something that cannot be shown.
    Unreadable(SharedString),
    /// The system said no.
    Failed(SharedString),
    /// The editor holds something else than the file, so saving is not possible.
    Altered,
}

impl Notice {
    fn words(&self) -> SharedString {
        match self {
            Self::Changed => "Another program has changed this file since it was opened.".into(),
            Self::Gone => "This file was deleted or moved. Its text is only here now.".into(),
            Self::Unwritable(error) => format!("Not saved: {error}.").into(),
            Self::Unreadable(error) => format!("The changed file cannot be shown: {error}.").into(),
            Self::Failed(error) => format!("Not saved: {error}.").into(),
            Self::Altered => "This text cannot be edited without changing the rest of it.".into(),
        }
    }
}

impl EditorView {
    pub(super) fn set_notice(&mut self, notice: Option<Notice>, cx: &mut Context<Self>) {
        self.notice = notice;
        // A file that is gone makes its text unsaved.
        cx.emit(super::EditorEvent::UnsavedChanged);
        cx.notify();
    }

    pub(super) fn notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let notice = self.notice.as_ref()?;
        let palette = cx.strata().palette();
        let words = notice.words();
        let button = |id: &'static str, label: &'static str| word_button(id, label, Room::Bar);
        let buttons = match notice {
            Notice::Changed => vec![
                button("read-again", "Load the new text")
                    .on_click(cx.listener(|view, _, window, cx| view.read_again(window, cx))),
                button("keep-mine", "Save mine over it")
                    .on_click(cx.listener(|view, _, window, cx| view.save_regardless(window, cx))),
            ],
            Notice::Unreadable(_) => vec![
                button("keep-mine", "Save mine over it")
                    .on_click(cx.listener(|view, _, window, cx| view.save_regardless(window, cx))),
            ],
            Notice::Gone => vec![
                button("save-again", "Save it again")
                    .on_click(cx.listener(|view, _, window, cx| view.save_regardless(window, cx))),
            ],
            Notice::Unwritable(_) => vec![
                button("in-utf8", "Save as UTF-8")
                    .on_click(cx.listener(|view, _, window, cx| view.save_in_utf8(window, cx))),
            ],
            Notice::Failed(_) => vec![button("try-again", "Try again").on_click(cx.listener(
                |view, _, window, cx| {
                    view.save(window, cx).detach();
                },
            ))],
            Notice::Altered => Vec::new(),
        };
        let bar = div()
            .id("notice")
            .role(Role::Alert)
            .aria_label(words.clone())
            .test_support()
            .flex_none()
            .px(space::MEDIUM)
            .py(space::SMALL)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(space::SMALL)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .bg(palette.raised.hsla())
            .text_sm()
            .child(
                Icon::new(IconName::TriangleAlert)
                    .with_size(px(16.0))
                    .flex_none()
                    .text_color(palette.danger.hsla()),
            )
            .child(div().flex_1().min_w(px(180.0)).child(words))
            // In a narrow pane they move below the words, but stay together.
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::SMALL)
                    .ml_auto()
                    .children(buttons),
            );
        Some(bar.into_any_element())
    }
}
