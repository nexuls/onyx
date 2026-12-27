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

use self::coming::{Coming, Next};
use crate::files::{Files, open_with};
use crate::own_app::View;
use crate::thumbnails;

mod coming;
mod leaving;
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
    coming: Option<Coming>,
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
        in_text || self.glance.read(cx).is_typing(window, cx)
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
            self.in_tab = false;
        }
        self.file = Some((path, category));
        self.look(window, cx);
    }

    /// Shows nothing.
    pub(crate) fn forget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.file, self.coming, self.in_tab) = (None, None, false);
        self.glance.update(cx, GlanceView::forget);
        self.put(None, window, cx);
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

    /// Finds out what the file needs.
    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, category)) = self.file.clone() else {
            return;
        };
        let may_be_text = match category {
            Category::Document | Category::Code | Category::Other => true,
            Category::Folder
            | Category::Image
            | Category::Audio
            | Category::Video
            | Category::Archive => false,
        };
        if !may_be_text || self.in_tab {
            self.look_at(path, category, window, cx);
            return;
        }
        let is_there = |text: &Entity<EditorView>| *text.read(cx).path() == path;
        if self.text().is_some_and(is_there) {
            // It follows its file by itself.
            self.coming = None;
            return;
        }
        let looked = path.clone();
        // Some PDFs have nothing but letters in them.
        let is_text = cx.background_spawn(async move { View::of(&looked) == Some(View::Text) });
        let looking = cx.spawn_in(window, async move |reader, cx| {
            let is_text = is_text.await;
            // Fails when the folder was closed.
            let _ = reader.update_in(cx, |reader, window, cx| {
                let files = reader.files.upgrade();
                reader.in_tab = files.is_some_and(|files| files.read(cx).has_text(&path, cx));
                if is_text && !reader.in_tab {
                    reader.read(path, window, cx);
                } else {
                    reader.look_at(path, category, window, cx);
                }
            });
        });
        self.wait_for(Next::Unknown { _looking: looking }, window, cx);
    }

    /// Opens a text to change it.
    fn read(&mut self, path: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        let view = open_text(path, window, cx);
        let around = self.around;
        view.update(cx, |view, _| match around {
            Around::Files => view.stand_beside(),
            Around::Card => view.stand_on_card(),
        });
        let seen = cx.observe_in(&view, window, |reader, view, window, cx| {
            if view.read(cx).is_settled() {
                reader.arrive(window, cx);
            }
        });
        self.wait_for(Next::Text { view, _seen: seen }, window, cx);
    }

    /// Only looks at a file.
    fn look_at(
        &mut self,
        path: AbsPath,
        category: Category,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let seen = cx.observe_in(&self.glance, window, |reader, glance, window, cx| {
            if glance.read(cx).is_settled(cx) {
                reader.arrive(window, cx);
            }
        });
        self.glance
            .update(cx, |glance, cx| glance.show(path, category, cx));
        self.wait_for(Next::Glance { _seen: seen }, window, cx);
    }
}
