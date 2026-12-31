//! [`Reader`]: one file outside of the tabs, in the sidebar or on the card of the quick
//! preview (PRV-04). A text can be changed there, and anything else is only looked at.
//!
//! What somebody has typed must never go with the next file or a click beside the card. So
//! a text with changes moves into a tab of its own as soon as something else comes here.
//! And one that is open in a tab is only looked at here, since two editors of one file
//! would get into each other's way.

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, KeyBinding, NoAction, Subscription,
    WeakEntity, Window, actions,
};
use onyx_core::{AbsPath, Category};
use onyx_editor_ui::EditorView;
use onyx_preview_ui::GlanceView;
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

use self::coming::Next;
use self::inside::Inside;
use self::playing::Film;
use crate::files::{Files, open_with};
use crate::thumbnails;

mod coming;
mod inside;
mod leaving;
mod looking;
mod playing;
mod render;

const CONTEXT: &str = "Reader";

actions!(
    reader,
    [
        /// Gives the keys back to where the file was chosen.
        LeaveText
    ]
);

pub(crate) fn init(cx: &mut App) {
    let reader = Some(CONTEXT);
    cx.bind_keys([KeyBinding::new("escape", LeaveText, reader)]);
    // On a page they would undo what was done with files, which nobody expects there.
    let undo = [main_key!("z"), main_key!("shift-z"), main_key!("y")];
    cx.bind_keys(undo.map(|key| KeyBinding::new(key, NoAction, reader)));
}

/// Its command, in words.
pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "Text beside the files, or in the quick preview",
        shortcuts: vec![Shortcut::new("Leave the text", LeaveText)],
    }
}

/// What whoever has the reader needs to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReaderEvent {
    /// The user is done with the text, and wants the keys where they were.
    KeysLeft,
    /// The file is in front in a tab now, because the user wanted that.
    ShownInTab,
    /// A film has come, and wants the keys.
    FilmCame,
    /// The film that had the keys has gone.
    FilmGone,
}

/// An editor for one file. A page in it can show its pictures.
pub(crate) fn open_text(file: AbsPath, window: &mut Window, cx: &mut App) -> Entity<EditorView> {
    let pictures = thumbnails::for_texts(cx);
    cx.new(|cx| {
        let mut view = EditorView::new(file, window, cx);
        view.set_pictures(pictures);
        view
    })
}

/// Where a reader is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Around {
    /// The files, one of which it shows.
    Files,
    /// The card of the quick preview, with a title and buttons.
    Card,
}

/// Shows one file.
pub(crate) struct Reader {
    /// Whose tabs take the texts from here.
    files: WeakEntity<Files>,
    around: Around,
    /// What was asked for last. It may not be on screen yet.
    file: Option<(AbsPath, Category)>,
    /// On screen while there is no text.
    glance: Entity<GlanceView>,
    text: Option<Text>,
    film: Option<Film>,
    archive: Option<Inside>,
    /// What is made ready while a loader stands in its place.
    coming: Option<Next>,
    /// A tab has the file, so it is only looked at here.
    in_tab: bool,
    keys: FocusHandle,
    _wishes: Subscription,
}

struct Text {
    view: Entity<EditorView>,
    _events: Subscription,
}

impl EventEmitter<ReaderEvent> for Reader {}

impl Reader {
    /// Shows nothing yet.
    pub(crate) fn new(
        around: Around,
        files: WeakEntity<Files>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut glance = GlanceView::new(thumbnails::model(cx));
        match (around, open_with()) {
            (Around::Card, _) => glance.make_pages_at_once(),
            // Whoever walks through a folder wants no other program to start.
            (Around::Files, Some(tool)) => glance.set_elsewhere(tool),
            (Around::Files, None) => {}
        }
        let glance = cx.new(|_| glance);
        let wishes = cx.subscribe_in(&glance, window, Self::on_glance_event);
        Self {
            files,
            around,
            file: None,
            glance,
            text: None,
            film: None,
            archive: None,
            coming: None,
            in_tab: false,
            keys: cx.focus_handle(),
            _wishes: wishes,
        }
    }

    /// What shows files that are no text.
    pub(crate) const fn glance(&self) -> &Entity<GlanceView> {
        &self.glance
    }

    /// The text on screen, if it is one that can be changed.
    pub(crate) fn text(&self) -> Option<&Entity<EditorView>> {
        self.text.as_ref().map(|text| &text.view)
    }

    /// The file that was asked for last.
    pub(crate) fn file(&self) -> Option<&AbsPath> {
        self.file.as_ref().map(|(path, _)| path)
    }

    /// Whether keys go to the text, or to a field of a document.
    pub(crate) fn is_typing(&self, window: &Window, cx: &App) -> bool {
        let in_text = self.text.is_some() && self.keys.contains_focused(window, cx);
        let archive = self.archive.as_ref();
        in_text
            || archive.is_some_and(|it| it.view.read(cx).is_typing(window, cx))
            || self.glance.read(cx).is_typing(window, cx)
    }

    /// Whether everything that was asked for is on screen.
    #[cfg(test)]
    pub(crate) fn is_settled(&self, cx: &App) -> bool {
        self.coming.is_none() && self.glance.read(cx).is_drawn(cx)
    }

    /// Shows a file. Called again for the same one, it looks whether something has changed.
    pub(crate) fn show(
        &mut self,
        path: AbsPath,
        category: Category,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file() != Some(&path) {
            self.expect(&path, category, window, cx);
        }
        self.file = Some((path, category));
        self.look(window, cx);
    }

    /// Lets go of the file on screen, since this one will be asked for in a moment.
    pub(crate) fn expect(
        &mut self,
        path: &AbsPath,
        category: Category,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        (self.file, self.coming, self.in_tab) = (None, None, false);
        self.glance
            .update(cx, |glance, cx| glance.expect(path, category, cx));
        self.clear(window, cx);
    }

    /// Shows nothing.
    pub(crate) fn forget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.file, self.coming, self.in_tab) = (None, None, false);
        self.glance.update(cx, GlanceView::forget);
        self.clear(window, cx);
    }

    /// Somebody has opened or closed tabs, and this file is in one of them or not.
    pub(crate) fn note_tab(&mut self, in_tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_tab != in_tab && self.file.is_some() {
            self.in_tab = in_tab;
            // Changes stay where the user has made them.
            if !self.has_changes(cx) {
                self.look(window, cx);
            }
            cx.notify();
        }
    }
}
