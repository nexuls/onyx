//! [`StatusLine`]: where the cursor is, and how the text is stored. For the bar at the
//! bottom of a pane, which decides what there is room for.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, Role, SharedString, Subscription, div, px};
use onyx_editor::Indent;
use onyx_ui::components::{Room, word_button};

use super::{EditorView, State};
use crate::actions::{CloseLine, LINE_CONTEXT};

/// Follows the text in one editor, or none.
#[derive(Default)]
pub struct StatusLine {
    editor: Option<(Entity<EditorView>, [Subscription; 2])>,
}

impl StatusLine {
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

    /// What there is to say now. `None` if there is no text.
    #[must_use]
    pub fn parts(&self, cx: &App) -> Option<StatusParts> {
        let (editor, _) = self.editor.as_ref()?;
        let view = editor.read(cx);
        // A page has no lines to be on.
        let State::Open(open) = &view.state else {
            return None;
        };
        if view.is_page() {
            return None;
        }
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
        Some(StatusParts {
            place: place(editor, cx),
            indentation: part("indent", "Indentation", indent),
            encoding: part("encoding", "Encoding", open.form.encoding().name()),
            endings: part("endings", "Line endings", open.form.endings().name()),
            saved: part("saved", "Changes", state),
        })
    }
}

/// The parts of the line, from left to right.
pub struct StatusParts {
    /// The line and column of the cursor, or a field to go somewhere else.
    pub place: AnyElement,
    /// How the lines are indented.
    pub indentation: AnyElement,
    /// How letters are stored.
    pub encoding: AnyElement,
    /// How lines end.
    pub endings: AnyElement,
    /// Whether everything is on the disk.
    pub saved: AnyElement,
}

/// Where the cursor is. A click asks for another place.
fn place(editor: &Entity<EditorView>, cx: &App) -> AnyElement {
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
    word_button("place", place, Room::Row)
        .ghost()
        .tooltip("Go to a line")
        .on_click(move |_, window, cx| {
            editor.update(cx, |view, cx| view.ask_for_line(window, cx));
        })
        .into_any_element()
}

fn part(id: &'static str, label: &'static str, words: impl Into<SharedString>) -> AnyElement {
    let words = words.into();
    div()
        .id(id)
        .role(Role::Status)
        .aria_label(label)
        .aria_value(words.clone())
        .test_support()
        .flex_none()
        .child(words)
        .into_any_element()
}
