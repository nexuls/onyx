//! Draws the editor, and the line about the file below it.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, Input};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Role, Window, div, px};
use onyx_editor::OpenError;
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::notice::Notice;
use super::{EditorEvent, EditorView, Open, State};
use crate::actions::{CONTEXT, CloseLine, GoToLine, LINE_CONTEXT, Save, ToggleWrap};

impl Render for EditorView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.state {
            // Nearly always shorter than anyone could read.
            // The rest is there at once, so that nothing jumps when files change.
            State::Opening => div().flex_1().child(self.toolbar(cx)).into_any_element(),
            State::Failed(error) => Self::failure(error, cx),
            State::Open(open) => {
                let foot = self.foot(open, cx);
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(self.toolbar(cx))
                    .children(self.notice(cx))
                    .child(self.text())
                    .child(foot)
                    .into_any_element()
            }
        };
        div()
            .id("text-editor")
            .key_context(CONTEXT)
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
            .on_action(cx.listener(|view, _: &CloseLine, window, cx| {
                view.close_line(window, cx);
            }))
            .on_action(cx.listener(|view, _: &ToggleWrap, window, cx| {
                view.toggle_wrap(window, cx);
            }))
            .child(body)
    }
}

impl EditorView {
    fn text(&self) -> impl IntoElement + use<> {
        div().flex_1().min_h_0().child(
            Editor::new(&self.editor)
                .appearance(false)
                .bordered(false)
                .readonly(matches!(self.notice, Some(Notice::Altered)))
                .aria_label("Text")
                .size_full(),
        )
    }

    /// Where the cursor is, and how the text is stored.
    fn foot(&self, open: &Open, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let place = self.editor.read(cx).cursor_position();
        let place = format!("Line {}, column {}", place.line + 1, place.character + 1);
        let place = match &self.line {
            Some((input, _)) => div()
                .key_context(LINE_CONTEXT)
                .w(px(110.0))
                .child(Input::new(input).xsmall().aria_label("Go to line"))
                .into_any_element(),
            None => Button::new("place")
                .ghost()
                .xsmall()
                .label(place)
                .tooltip("Go to a line")
                .on_click(cx.listener(|view, _, window, cx| view.ask_for_line(window, cx)))
                .into_any_element(),
        };
        let state = if open.saving.is_some() {
            "Saving…"
        } else if self.is_unsaved(cx) {
            "Not saved"
        } else {
            "Saved"
        };
        div()
            .id("about-text")
            .role(Role::Status)
            .aria_label(state)
            .test_support()
            .flex_none()
            .h(px(28.0))
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::MEDIUM)
            .overflow_hidden()
            .border_t_1()
            .border_color(palette.hairline.hsla())
            .text_xs()
            .whitespace_nowrap()
            .text_color(palette.muted.hsla())
            .child(place)
            .child(div().flex_1())
            .child(state)
            .child(open.form.endings().name())
            .child(open.form.encoding().name())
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
            OpenError::Failed(_) => Button::new("try-again")
                .label("Try again")
                .on_click(cx.listener(|view, _, window, cx| view.open(window, cx))),
            OpenError::TooLarge | OpenError::NotText(_) => Button::new("other-app")
                .label("Open with its usual app")
                .on_click(cx.listener(|view, _, _, cx| {
                    cx.emit(EditorEvent::OtherAppWanted(view.path.clone()));
                })),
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
