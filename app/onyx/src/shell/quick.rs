//! The quick preview: a card with the chosen file, over the folder that it is in (PRV-02).
//!
//! The folder decides what is on the card. Going on means choosing the next file there, so
//! that it is the one in question when the card is gone.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, Subscription, Window};
use onyx_browse_ui::{BrowseEvent, BrowseView};
use onyx_core::{AbsPath, NonEmpty};
use onyx_preview_ui::{Looked, Step, ViewerEvent, ViewerView};

use super::Shell;
use super::dialog::Content;
use crate::files::viewer_tools;
use crate::thumbnails;

impl Shell {
    /// Shows what is chosen in the folder on screen.
    pub(super) fn show_quick_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(files) = self.files.read(cx).view(cx).cloned() else {
            return;
        };
        let Some(looked) = in_question(files.read(cx)) else {
            return;
        };
        let pictures = thumbnails::model(cx);
        let view = cx.new(|cx| ViewerView::card(looked, pictures, cx));
        view.update(cx, |view, cx| {
            view.set_tools(viewer_tools());
            view.focus(window, cx);
        });
        let behind = files.clone();
        let events = cx.subscribe_in(&view, window, move |shell, _, event, window, cx| {
            shell.on_quick_event(&behind, *event, window, cx);
        });
        let card = view.downgrade();
        let choices = cx.subscribe_in(&files, window, move |shell, files, event, window, cx| {
            if !matches!(event, BrowseEvent::Chosen(_) | BrowseEvent::FilesChanged) {
                return;
            }
            // The last one may have been deleted.
            match in_question(files.read(cx)) {
                Some(looked) => {
                    let _ = card.update(cx, |card, cx| card.show(looked, cx));
                }
                None => shell.close_dialog(window, cx),
            }
        });
        let events = Subscription::join(events, choices);
        self.show_dialog(Content::QuickPreview(view), events, window, cx);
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
            // Only a tab goes on by itself.
            ViewerEvent::FileChanged => {}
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
            Some(Content::QuickPreview(card)) => Some(card),
            _ => None,
        };
        let in_tab = || {
            let viewer = self.files.read(cx).current(cx).read(cx).viewer()?;
            let has_keys = viewer.focus_handle(cx).contains_focused(window, cx);
            has_keys.then_some(viewer)
        };
        let viewer = on_card.or_else(in_tab)?;
        Some(NonEmpty::one(viewer.read(cx).path().clone()))
    }
}

fn in_question(files: &BrowseView) -> Option<Looked> {
    let row = files.in_question()?;
    Some(Looked {
        path: files.folder().join(&row.name),
        category: row.category,
        modified: row.modified,
    })
}
