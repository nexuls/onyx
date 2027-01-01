//! [`EditorView`]: the state of an open text file.

use gpui_kit::component::input::{EditorState, InputEvent, InputState, Rope, TabSize};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, Subscription, Task};
use gpui_kit::{SharedString, Window};
use onyx_core::AbsPath;
use onyx_editor::{Document, Form, Indent, Link, OpenError, Seen, Settings, language};
use onyx_ui::ActiveSettings as _;

use self::notice::Notice;
use self::page::Page;
pub use self::status_line::{StatusLine, StatusParts};

mod asking;
mod crumbs;
mod disk;
mod edges;
mod following;
mod line;
mod notice;
mod page;
mod render;
mod saving;
mod status_line;
#[cfg(test)]
mod tests;
mod toolbar;

use crate::Pictures;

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
    /// The user pressed a link that leads out of the text.
    LinkWanted(Link),
    /// What was typed is in the file now.
    Saved,
    /// The user wants to see the page that the file describes, as browsers show it.
    PageWanted(AbsPath),
    /// The user wants the text in a tab of its own.
    TabWanted,
}

/// One text file.
pub struct EditorView {
    path: AbsPath,
    way: Way,
    editor: Entity<EditorState>,
    state: State,
    notice: Option<Notice>,
    /// Only Markdown has one.
    page: Option<Page>,
    /// Without them, a page has no pictures.
    pictures: Option<Pictures>,
    /// The field for the number of a line, while it is open.
    line: Option<(Entity<InputState>, Subscription)>,
    /// Whether code has its colours now.
    shows_colors: bool,
    /// Saves what was typed, once nothing more is.
    autosaving: Option<Task<()>>,
    /// Has the keys while there is no text.
    focus: FocusHandle,
    /// Hears of changes by other programs.
    #[allow(dead_code, reason = "kept because dropping it ends the task")]
    following: Task<()>,
    opening: Task<()>,
    _subscriptions: [Subscription; 3],
}

/// What is said about where the file is.
enum Way {
    /// Every folder.
    Whole,
    /// Those from this one on, which is called so.
    From(AbsPath, SharedString),
    /// Nothing, since the file is chosen right beside it.
    Beside,
    /// Nothing, since a title above it has the name, and a button to open it.
    Card,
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
            State::Open(_) if !self.is_page() => self.editor.focus_handle(cx),
            State::Open(_) | State::Opening | State::Failed(_) => self.focus.clone(),
        }
    }
}

impl EditorView {
    /// Opens a file. It is read in the background.
    pub fn new(path: AbsPath, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings: Settings = cx.settings();
        let editor = cx.new(|cx| {
            let mut editor = EditorState::new(window, cx)
                .soft_wrap(settings.wraps)
                .line_number(settings.line_numbers);
            editor.set_scrollbar_renderer(Some(edges::renderer(cx.weak_entity())));
            editor
        });
        let focus = cx.focus_handle();
        let subscriptions = [
            cx.subscribe_in(&editor, window, |view, _, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    view.note_change(cx);
                    view.autosave_soon(window, cx);
                }
            }),
            cx.on_focus_out(&focus, window, |view, _, window, cx| {
                view.autosave_on_leaving(window, cx);
            }),
            onyx_ui::follow_settings_in::<Settings, _>(window, cx, Self::follow_settings),
        ];
        let mut view = Self {
            following: Self::follow(path.clone(), window, cx),
            path,
            way: Way::Whole,
            editor,
            state: State::Opening,
            notice: None,
            page: None,
            pictures: None,
            line: None,
            shows_colors: settings.colors,
            autosaving: None,
            focus,
            opening: Task::ready(()),
            _subscriptions: subscriptions,
        };
        view.page = Page::of(&view, cx);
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
        self.way = Way::From(folder, name);
    }

    /// Leaves out the way to the file, for a place beside it, and offers a tab instead.
    pub fn stand_beside(&mut self) {
        self.way = Way::Beside;
    }

    /// Shows the whole way to the file, as at the beginning.
    pub fn stand_alone(&mut self) {
        self.way = Way::Whole;
    }

    /// Leaves out everything that is on the card around it already.
    pub fn stand_on_card(&mut self) {
        self.way = Way::Card;
    }

    /// Lets a page show pictures, those from the web once the user wants them.
    pub fn set_pictures(&mut self, pictures: Option<Pictures>) {
        self.pictures = pictures;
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
        let indent = Indent::of(&text, language.as_deref(), cx.settings::<Settings>().indent);
        let language = language.filter(|_| self.shows_colors && text.len() <= MOST_COLORED);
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
        self.fill_page(cx);
        if had_focus {
            window.focus(&self.focus_handle(cx), cx);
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
        self.fill_page(cx);
        cx.notify();
    }
}
