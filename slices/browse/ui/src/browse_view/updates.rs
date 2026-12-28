//! Brings what comes from elsewhere onto the screen: from the thread of the folder, the path
//! bar and the settings.

use gpui_kit::{Context, Entity, ScrollStrategy, Task, Window, px};
use onyx_browse::{Feed, FolderError, Habits, Listing, Options, Snapshot, Visit};
use onyx_core::AbsPath;
use onyx_ui::ActiveSettings as _;

use super::{BrowseView, Screen};
use crate::path_bar::{PathBar, PathBarEvent};
use crate::{BrowseEvent, words};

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
            while let Ok(snapshot) = snapshots.recv().await {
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
            && matches!(self.screen, Screen::Opening)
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

    pub(super) fn on_path_bar_event(
        &mut self,
        _: &Entity<PathBar>,
        event: &PathBarEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PathBarEvent::Chosen(folder) => self.go_to(folder.clone(), cx),
            PathBarEvent::FilesDropped { files, into } => {
                let (files, into) = (files.clone(), into.clone());
                // The files stay in focus, and so do the keys.
                return cx.emit(BrowseEvent::FilesDropped { files, into });
            }
            PathBarEvent::Closed => {}
        }
        window.focus(&self.focus, cx);
    }

    pub(super) fn update_status(&mut self) {
        let status = self.rows().map(|rows| words::status(rows, &self.selection));
        let live = !matches!(&self.screen, Screen::Showing(snapshot) if !snapshot.live);
        self.status = match status {
            // Better to say so than to show old files as if they were current.
            Some(status) if !live => {
                format!("{status} (changes do not appear here by themselves, F5 updates)").into()
            }
            status => status.unwrap_or_default().into(),
        };
    }

    /// Names and clicks are looked up when they are needed, but counting takes time.
    pub(super) fn follow_habits(&mut self, cx: &mut Context<Self>) {
        let uncounted = !cx.settings::<Habits>().counts;
        if self.options.uncounted != uncounted {
            self.options.uncounted = uncounted;
            self.feed.set_options(self.options.clone());
        }
        cx.notify();
    }
}
