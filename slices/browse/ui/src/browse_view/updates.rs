//! Brings what the thread of the folder publishes onto the screen.

use std::time::Duration;

use gpui_kit::{Context, ScrollStrategy, Task, px};
use onyx_browse::{Feed, FolderError, Listing, Options, Snapshot, Visit};
use onyx_core::AbsPath;

use super::{BrowseView, Screen};
use crate::BrowseEvent;

/// Quicker folders never show that they are loading, which would only flicker.
const PATIENCE: Duration = Duration::from_millis(150);

impl BrowseView {
    pub(super) fn open(folder: AbsPath, options: Options, cx: &Context<Self>) -> (Feed, Task<()>) {
        // Room for one: a snapshot that was not drawn yet is replaced by the
        // next, so a busy folder cannot pile up work here.
        let (sender, snapshots) = async_channel::bounded(1);
        let feed = Feed::open(folder, options, move |snapshot| {
            // Fails when the view has moved on.
            let _ = sender.force_send(snapshot);
        });
        let updates = cx.spawn(async move |view, cx| {
            let patience = cx.background_executor().timer(PATIENCE);
            let waiting = cx.spawn({
                let view = view.clone();
                async move |cx| {
                    patience.await;
                    let _ = view.update(cx, |view, cx| {
                        view.screen = Screen::Opening { long: true };
                        cx.notify();
                    });
                }
            });
            let mut waiting = Some(waiting);
            while let Ok(snapshot) = snapshots.recv().await {
                waiting.take();
                if view
                    .update(cx, |view, cx| view.receive(snapshot, cx))
                    .is_err()
                {
                    return;
                }
            }
        });
        (feed, updates)
    }

    fn receive(&mut self, snapshot: Snapshot, cx: &mut Context<Self>) {
        // Someone typed the path of a file: show it where it lies.
        if let Listing::Failed(FolderError::NotAFolder) = snapshot.listing
            && matches!(self.screen, Screen::Opening { .. })
            && let (Some(parent), cursor) = (self.folder().parent(), self.folder().name())
        {
            self.history.replace(Visit {
                cursor,
                ..Visit::new(parent)
            });
            return self.show_visit(cx);
        }

        let top = self.top_row(cx);
        if let Some(rows) = snapshot.listing.rows() {
            let appeared = self.selection.follow(rows);
            if let Some(band) = &mut self.band {
                band.follow(rows);
            }
            let anchor = self.awaited_top.as_ref();
            if let Some(position) = anchor.and_then(|name| rows.position(name)) {
                self.awaited_top = None;
                self.scroll_to(position, px(0.0), cx);
            } else if let Some(position) = appeared {
                self.reveal(position, ScrollStrategy::Center);
            } else if let Some((name, offset)) = top
                && self.rows().is_some_and(|old| old.order() == rows.order())
                && let Some(position) = rows.position(&name)
            {
                // Files that come and go above must not move what is on screen.
                self.scroll_to(position, offset, cx);
            }
        }
        self.screen = Screen::Showing(snapshot);
        self.rename_awaited(cx);
        self.update_status();
        cx.emit(BrowseEvent::FilesChanged);
        cx.notify();
    }
}
