//! The quick preview: a card with the chosen file, over the folder that it is in (PRV-02).
//!
//! The folder decides what is on the card. Going on means choosing the next file there, so
//! that it is the one in question when the card is gone.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, Subscription, Window};
use onyx_browse_ui::{BrowseEvent, BrowseView};
use onyx_core::{AbsPath, NonEmpty};
use onyx_player_ui::Way;
use onyx_preview_ui::{CardBody, Looked, Step, ViewerEvent, ViewerView};

use super::Shell;
use super::dialog::Content;
use crate::files::{Spot, viewer_tools};
use crate::reader::{Around, Reader, ReaderEvent};

impl Shell {
    /// Shows what is chosen in the folder on screen.
    pub(super) fn show_quick_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(files) = self.files.read(cx).view(cx).cloned() else {
            return;
        };
        let Some(looked) = in_question(files.read(cx)) else {
            return;
        };
        let tabs = self.files.downgrade();
        let reader = cx.new(|cx| Reader::new(Around::Card, tabs, window, cx));
        read(&reader, &looked, window, cx);
        let typing = reader.downgrade();
        let body = CardBody {
            view: reader.clone().into(),
            glance: reader.read(cx).glance().clone(),
            is_typing: Box::new(move |window, cx| {
                let reader = typing.upgrade();
                reader.is_some_and(|reader| reader.read(cx).is_typing(window, cx))
            }),
        };
        let view = cx.new(|cx| ViewerView::card(looked, body, cx));
        view.update(cx, |view, cx| {
            view.set_tools(viewer_tools());
            view.focus(window, cx);
        });
        let behind = files.clone();
        let events = cx.subscribe_in(&view, window, move |shell, _, event, window, cx| {
            shell.on_quick_event(&behind, *event, window, cx);
        });
        let card = view.downgrade();
        let leaving = cx.subscribe_in(&reader, window, {
            let card = card.clone();
            move |shell, _, event, window, cx| match event {
                ReaderEvent::KeysLeft | ReaderEvent::FilmGone => {
                    let _ = card.update(cx, |card, cx| card.focus(window, cx));
                }
                ReaderEvent::FilmCame => shell.focus_top(window, cx),
                ReaderEvent::ShownInTab => shell.close_dialog(window, cx),
            }
        });
        let shown = reader.clone();
        let choices = cx.subscribe_in(&files, window, move |shell, files, event, window, cx| {
            if !matches!(event, BrowseEvent::Chosen(_) | BrowseEvent::FilesChanged) {
                return;
            }
            // The last one may have been deleted.
            match in_question(files.read(cx)) {
                Some(looked) => {
                    read(&shown, &looked, window, cx);
                    let _ = card.update(cx, |card, cx| card.show(looked, cx));
                }
                None => shell.close_dialog(window, cx),
            }
        });
        let events = Subscription::join(Subscription::join(events, choices), leaving);
        self.show_dialog(Content::QuickPreview(view, reader), events, window, cx);
    }

    /// A film on the card has the keys that go to the next file. In the sidebar they do
    /// nothing, since the folder beside it has its own.
    pub(super) fn step_from_film(&self, way: Way, cx: &mut Context<Self>) {
        let is_on_card = matches!(self.content(), Some(Content::QuickPreview(..)));
        // A film that fills the window would not be the one on the card any more.
        if let Some(files) = self.files.read(cx).view(cx).cloned()
            && is_on_card
            && !self.has_stage()
        {
            files.update(cx, |files, cx| match way {
                Way::On => files.go_by(1, cx),
                Way::Back => files.go_by(-1, cx),
            });
        }
    }

    /// Puts a text that was changed on the card into a tab, before the card goes.
    pub(super) fn keep_text_of_card(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Content::QuickPreview(_, reader)) = self.content() else {
            return;
        };
        let text = reader.update(cx, |reader, cx| reader.take_changed(window, cx));
        if let Some(text) = text {
            self.files.update(cx, |files, cx| {
                files.receive(text, Spot::Behind, window, cx);
            });
        }
    }

    fn on_quick_event(
        &mut self,
        files: &Entity<BrowseView>,
        event: ViewerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ViewerEvent::StepWanted(step) => files.update(cx, |files, cx| match step {
                Step::Next => files.go_by(1, cx),
                Step::Previous => files.go_by(-1, cx),
                Step::Down => files.go_by_lines(1, cx),
                Step::Up => files.go_by_lines(-1, cx),
            }),
            ViewerEvent::OpenWanted => {
                self.close_dialog(window, cx);
                files.update(cx, BrowseView::open_cursor);
            }
            ViewerEvent::Closed => self.close_dialog(window, cx),
            // Only a tab goes on by itself, and gives talks. The reader on the card opens texts.
            ViewerEvent::FileChanged | ViewerEvent::TextWanted | ViewerEvent::Talk(_) => {}
        }
    }
}

impl Shell {
    /// The file that somebody looks at now, on the card or in a tab that has the keys.
    pub(super) fn looked_at(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<NonEmpty<AbsPath>> {
        let on_card = match self.content() {
            Some(Content::QuickPreview(card, _)) => Some(card),
            _ => None,
        };
        let in_tab = || {
            let tab = self.files.read(cx).current(cx).read(cx);
            let has_keys = tab.focus_handle(cx).contains_focused(window, cx);
            let viewed = tab.viewer().map(|viewer| viewer.read(cx).path());
            let path = viewed.or_else(|| Some(tab.player()?.read(cx).path()));
            let path = path.or_else(|| Some(tab.archive()?.read(cx).path()));
            path.filter(|_| has_keys)
        };
        let path = on_card.map(|card| card.read(cx).path()).or_else(in_tab)?;
        Some(NonEmpty::one(path.clone()))
    }
}

fn read(reader: &Entity<Reader>, looked: &Looked, window: &mut Window, cx: &mut Context<Shell>) {
    let (path, category) = (looked.path.clone(), looked.category);
    reader.update(cx, |reader, cx| reader.show(path, category, window, cx));
}

fn in_question(files: &BrowseView) -> Option<Looked> {
    let row = files.in_question()?;
    Some(Looked {
        path: files.folder().join(&row.name),
        category: row.category,
        modified: row.modified,
    })
}
