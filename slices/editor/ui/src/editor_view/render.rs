//! Draws the editor, or why there is none.

use gpui_kit::assets::IconName;
use gpui_kit::component::input::Editor;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Pixels, Window, div, px};
use onyx_editor::OpenError;
use onyx_ui::components::{Loader, Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::notice::Notice;
use super::page::Move;
use super::{EditorEvent, EditorView, State};
use crate::actions::{
    CONTEXT, GoToLine, LineDown, LineUp, PAGE, PageDown, PageEnd, PageStart, PageUp, Save,
    ToggleWrap, TurnPage,
};

/// How far an arrow key scrolls a page.
const LINE: Pixels = px(48.0);

impl Render for EditorView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.paint_italics(cx);
        let body = match &self.state {
            // All but the text is there at once, so that nothing jumps.
            State::Opening => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(self.toolbar(cx))
                .child(div().flex_1().min_h_0().child(Loader::new("text-loader")))
                .into_any_element(),
            State::Failed(error) => Self::failure(error, cx),
            State::Open(_) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(self.toolbar(cx))
                .children(self.notice(cx))
                .children(self.offer_pictures(cx))
                .child(self.draw_page(cx).unwrap_or_else(|| self.text()))
                .into_any_element(),
        };
        div()
            .id("text-editor")
            .key_context(if self.is_page() { PAGE } else { CONTEXT })
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .on_action(cx.listener(|view, _: &Save, window, cx| {
                view.save(window, cx).detach();
            }))
            .on_action(cx.listener(|view, _: &GoToLine, window, cx| {
                view.ask_for_line(window, cx);
            }))
            .on_action(cx.listener(|_, _: &ToggleWrap, _, cx| Self::toggle_wrap(cx)))
            .on_action(cx.listener(|view, _: &TurnPage, window, cx| view.turn_page(window, cx)))
            .on_action(cx.listener(|view, _: &LineUp, _, cx| view.move_page(Move::By(-LINE), cx)))
            .on_action(cx.listener(|view, _: &LineDown, _, cx| view.move_page(Move::By(LINE), cx)))
            .on_action(cx.listener(|view, _: &PageUp, _, cx| {
                view.move_page(Move::Screens(-1.0), cx);
            }))
            .on_action(cx.listener(|view, _: &PageDown, _, cx| {
                view.move_page(Move::Screens(1.0), cx);
            }))
            .on_action(cx.listener(|view, _: &PageStart, _, cx| view.move_page(Move::ToStart, cx)))
            .on_action(cx.listener(|view, _: &PageEnd, _, cx| view.move_page(Move::ToEnd, cx)))
            .child(body)
    }
}

impl EditorView {
    fn text(&self) -> AnyElement {
        let text = div().flex_1().min_h_0().child(
            Editor::new(&self.editor)
                .appearance(false)
                .bordered(false)
                .readonly(matches!(self.notice, Some(Notice::Altered)))
                .aria_label("Text")
                .size_full(),
        );
        text.into_any_element()
    }

    /// The file is not shown, and this is why.
    fn failure(error: &OpenError, cx: &mut Context<Self>) -> AnyElement {
        let palette = cx.strata().palette();
        let (icon, title) = match error {
            OpenError::TooLarge => (IconName::FileText, "This file is too large to edit"),
            OpenError::NotText(_) => (IconName::FileX, "This is not a text file"),
            OpenError::Failed(_) => (IconName::TriangleAlert, "This file cannot be opened"),
        };
        let details = match error {
            OpenError::NotText(_) => None,
            OpenError::TooLarge | OpenError::Failed(_) => {
                let mut words = error.to_string();
                if let Some(first) = words.get_mut(..1) {
                    first.make_ascii_uppercase();
                }
                Some(format!("{words}."))
            }
        };
        let button = match error {
            OpenError::Failed(_) => word_button("try-again", "Try again", Room::Open)
                .on_click(cx.listener(|view, _, window, cx| view.open(window, cx))),
            OpenError::TooLarge | OpenError::NotText(_) => {
                word_button("other-app", "Open with its usual app", Room::Open).on_click(
                    cx.listener(|view, _, _, cx| {
                        cx.emit(EditorEvent::OtherAppWanted(view.path.clone()));
                    }),
                )
            }
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::MEDIUM)
            .p(space::LARGE)
            .text_color(palette.muted.hsla())
            .child(Icon::new(icon).with_size(px(40.0)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(space::TIGHT)
                    .child(div().text_color(palette.text.hsla()).child(title))
                    .children(details.map(|details| div().text_sm().text_center().child(details))),
            )
            .child(button)
            .into_any_element()
    }
}
