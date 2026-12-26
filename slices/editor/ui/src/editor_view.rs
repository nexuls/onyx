//! [`EditorView`]: the state of an open text file.

use gpui_kit::component::input::{EditorState, InputEvent, InputState, Rope, TabSize};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Task};
use gpui_kit::{SharedString, Window};
use onyx_core::AbsPath;
use onyx_editor::{Document, Form, Indent, OpenError, Seen, language};

use self::notice::Notice;
pub use self::status_line::{StatusLine, StatusParts};

mod crumbs;
mod disk;
mod edges;
mod line;
mod notice;
mod render;
mod saving;
mod status_line;
#[cfg(test)]
mod tests;
mod toolbar;

/// Larger texts have no colours, since finding them takes too long.
const MOST_COLORED: usize = 1 << 20;

/// What the app has to do or to know.
#[derive(Clone, Debug)]
pub enum EditorEvent {
    /// The text was changed or saved, so its tab says something else.
    UnsavedChanged,
    /// The file is no text. The user wants the usual app for it.
    OtherAppWanted(AbsPath),
    /// The user chose a folder on the way to the file.
    FolderWanted(AbsPath),
}

/// One text file.
pub struct EditorView {
    path: AbsPath,
    /// Where the way to the file starts, and what that folder is called.
    start: Option<(AbsPath, SharedString)>,
    editor: Entity<EditorState>,
    state: State,
    notice: Option<Notice>,
    /// The field for the number of a line, while it is open.
    line: Option<(Entity<InputState>, Subscription)>,
    wraps: bool,
    /// Has the keys while there is no text.
    focus: FocusHandle,
    /// Hears of changes by other programs.
    #[allow(dead_code, reason = "kept because dropping it ends the task")]
    following: Task<()>,
    opening: Task<()>,
    _edits: Subscription,
}

enum State {
    Opening,
    Failed(OpenError),
    Open(Open),
}

/// What is known about the text in the editor.
struct Open {
    form: Form,
    /// What the lines begin with.
    indent: Indent,
    /// What the file was when it was read or saved last.
    seen: Seen,
    /// The text that is in the file. Cheap to keep, as it shares its parts with
    /// the one in the editor.
    saved: Rope,
    changed: bool,
    /// Ends when the text is written.
    saving: Option<async_channel::Receiver<()>>,
}

impl EventEmitter<EditorEvent> for EditorView {}

impl Focusable for EditorView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self.state {
            State::Open(_) => self.editor.focus_handle(cx),
            State::Opening | State::Failed(_) => self.focus.clone(),
        }
    }
}

impl EditorView {
    /// Opens a file. It is read in the background.
    pub fn new(path: AbsPath, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let mut editor = EditorState::new(window, cx).soft_wrap(true);
            editor.set_scrollbar_renderer(Some(edges::renderer(cx.weak_entity())));
            editor
        });
        let edits = cx.subscribe(&editor, |view, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                view.note_change(cx);
            }
        });
        let mut view = Self {
            following: Self::follow(path.clone(), window, cx),
            path,
            start: None,
            editor,
            state: State::Opening,
            notice: None,
            line: None,
            wraps: true,
            focus: cx.focus_handle(),
            opening: Task::ready(()),
            _edits: edits,
        };
        view.open(window, cx);
        view
    }

    /// The file.
    #[must_use]
    pub const fn path(&self) -> &AbsPath {
        &self.path
    }

    /// Shows the way to the file only from this folder on, if it is inside.
    pub fn start_way_at(&mut self, folder: AbsPath, name: SharedString) {
        self.start = Some((folder, name));
    }

    /// Whether the text would be lost now.
    #[must_use]
    pub fn is_unsaved(&self, cx: &App) -> bool {
        // A file that is gone leaves its text only here.
        if matches!(self.notice, Some(Notice::Gone)) {
            return true;
        }
        // `changed` follows with the next event, which may be too late for a tab
        // that is about to close. The lengths are always up to date.
        matches!(&self.state, State::Open(open)
            if open.changed || self.editor.read(cx).text().len() != open.saved.len())
    }

    /// Whether the file was read, or cannot be.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        !matches!(self.state, State::Opening)
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state = State::Opening;
        let path = self.path.clone();
        let read = cx.background_spawn(async move { Document::open(&path) });
        self.opening = cx.spawn_in(window, async move |view, cx| {
            let opened = read.await;
            // Fails when the tab has been closed.
            let _ = view.update_in(cx, |view, window, cx| match opened {
                Ok(document) => view.show(document, window, cx),
                Err(error) => {
                    view.state = State::Failed(error);
                    cx.notify();
                }
            });
        });
        cx.notify();
    }

    /// Puts the text into the editor for the first time.
    fn show(&mut self, document: Document, window: &mut Window, cx: &mut Context<Self>) {
        let Document { text, form, seen } = document;
        let language = language(&self.path, &text);
        let indent = Indent::of(&text, language.as_deref());
        let language = language.filter(|_| text.len() <= MOST_COLORED);
        let saved = Rope::from(text.as_str());
        let held = self.editor.update(cx, |editor, cx| {
            if let Some(language) = language {
                editor.set_highlighter(language, cx);
            }
            let (tab_size, hard_tabs) = match indent {
                Indent::Tab => (4, true),
                Indent::Spaces(count) => (count, false),
            };
            editor.set_tab_size(
                TabSize {
                    tab_size,
                    hard_tabs,
                },
                cx,
            );
            editor.set_value(SharedString::from(text), window, cx);
            editor.text().clone()
        });
        if held != saved {
            // Saving would change what nobody has touched.
            log::warn!(
                "the editor cannot hold {} as it is",
                self.path.as_path().display()
            );
            self.notice = Some(Notice::Altered);
        }
        let had_focus = self.focus.is_focused(window);
        self.state = State::Open(Open {
            form,
            indent,
            seen,
            saved: held,
            changed: false,
            saving: None,
        });
        if had_focus {
            window.focus(&self.editor.focus_handle(cx), cx);
        }
        cx.emit(EditorEvent::UnsavedChanged);
        cx.notify();
    }

    /// Compares the text with the one in the file.
    fn note_change(&mut self, cx: &mut Context<Self>) {
        let State::Open(open) = &mut self.state else {
            return;
        };
        let text = self.editor.read(cx).text();
        // Undoing everything makes a text unchanged again. The lengths nearly
        // always tell the difference already.
        let changed = text.len() != open.saved.len() || *text != open.saved;
        if changed != open.changed {
            open.changed = changed;
            cx.emit(EditorEvent::UnsavedChanged);
        }
        cx.notify();
    }

    fn toggle_wrap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.wraps = !self.wraps;
        let wraps = self.wraps;
        self.editor
            .update(cx, |editor, cx| editor.set_soft_wrap(wraps, window, cx));
        cx.notify();
    }
}
