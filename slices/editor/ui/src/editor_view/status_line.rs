//! [`StatusLine`]: where the cursor is, and how the text is stored. For the bar at the
//! bottom of the window, which shows it for the file in front.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, Role, SharedString, Subscription, Window, div, px};
use onyx_editor::Indent;
use onyx_ui::tokens::space;

use super::{EditorView, State};
use crate::actions::{CloseLine, LINE_CONTEXT};

/// Tells about the text in one editor, or is empty.
#[derive(Default)]
pub struct StatusLine {
    editor: Option<(Entity<EditorView>, [Subscription; 2])>,
}

impl StatusLine {
    /// Whether there is nothing to tell.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.editor.is_none()
    }

    /// Another editor is in front, or none.
    pub fn show(&mut self, editor: Option<Entity<EditorView>>, cx: &mut Context<Self>) {
        if self.editor.as_ref().map(|(shown, _)| shown) == editor.as_ref() {
            return;
        }
        self.editor = editor.map(|editor| {
            // The cursor moves in there without a word to the view.
            let text = editor.read(cx).editor.clone();
            let changes = [
                cx.observe(&editor, |_, _, cx| cx.notify()),
                cx.observe(&text, |_, _, cx| cx.notify()),
            ];
            (editor, changes)
        });
        cx.notify();
    }
}

impl Render for StatusLine {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = div().h_full().flex().items_center().gap(space::MEDIUM);
        let Some((editor, _)) = &self.editor else {
            return line;
        };
        let view = editor.read(cx);
        let State::Open(open) = &view.state else {
            return line;
        };
        let indent = match open.indent {
            Indent::Tab => "Tabs".into(),
            Indent::Spaces(count) => format!("Spaces: {count}"),
        };
        let state = if open.saving.is_some() {
            "Saving…"
        } else if view.is_unsaved(cx) {
            "Not saved"
        } else {
            "Saved"
        };
        line.child(place(editor, cx))
            .child(part("indent", "Indentation", indent))
            .child(part("encoding", "Encoding", open.form.encoding().name()))
            .child(part("endings", "Line endings", open.form.endings().name()))
            .child(part("saved", "Changes", state))
    }
}

/// Where the cursor is. A click asks for another place.
fn place(editor: &Entity<EditorView>, cx: &Context<StatusLine>) -> AnyElement {
    let view = editor.read(cx);
    let editor = editor.clone();
    if let Some((input, _)) = &view.line {
        return div()
            .key_context(LINE_CONTEXT)
            .on_action(move |_: &CloseLine, window, cx| {
                editor.update(cx, |view, cx| view.close_line(window, cx));
            })
            .w(px(110.0))
            .child(Input::new(input).xsmall().aria_label("Go to line"))
            .into_any_element();
    }
    let place = view.editor.read(cx).cursor_position();
    let place = format!("Ln {}, Col {}", place.line + 1, place.character + 1);
    Button::new("place")
        .ghost()
        .xsmall()
        .label(place)
        .tooltip("Go to a line")
        .on_click(move |_, window, cx| {
            editor.update(cx, |view, cx| view.ask_for_line(window, cx));
        })
        .into_any_element()
}

fn part(id: &'static str, label: &'static str, words: impl Into<SharedString>) -> impl IntoElement {
    let words = words.into();
    div()
        .id(id)
        .role(Role::Status)
        .aria_label(label)
        .aria_value(words.clone())
        .test_support()
        .flex_none()
        .child(words)
}
