//! Notices when another program changes the file (EDT-03).
//!
//! A text that nobody has touched here follows the file. Otherwise both versions
//! stay until the user decides.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Task, Window};
use onyx_core::AbsPath;
use onyx_editor::{Document, FileWatch, OnDisk};

use super::notice::Notice;
use super::{EditorView, State};

/// Programs write in several steps, and git removes a file before it puts
/// another one there.
const REST: Duration = Duration::from_millis(150);

impl EditorView {
    /// Looks at the file whenever something happened to it.
    pub(super) fn follow(path: AbsPath, window: &Window, cx: &Context<Self>) -> Task<()> {
        // One hint is as good as many.
        let (sender, hints) = async_channel::bounded(1);
        let start = cx.background_spawn(async move {
            FileWatch::start(&path, move || {
                let _ = sender.try_send(());
            })
        });
        cx.spawn_in(window, async move |view, cx| {
            // Dropping it ends the hints.
            let _watch = match start.await {
                Ok(watch) => watch,
                Err(error) => {
                    // Saving still finds out.
                    log::warn!("{error}");
                    return;
                }
            };
            while hints.recv().await.is_ok() {
                cx.background_executor().timer(REST).await;
                let looked = view.update_in(cx, |view, window, cx| view.look_at_disk(window, cx));
                if looked.is_err() {
                    return;
                }
            }
        })
    }

    fn look_at_disk(&self, window: &Window, cx: &Context<Self>) {
        let State::Open(open) = &self.state else {
            return;
        };
        let (path, seen) = (self.path.clone(), open.seen.clone());
        let expected = seen.clone();
        let found = cx.background_spawn(async move { OnDisk::look(&path, &seen) });
        cx.spawn_in(window, async move |view, cx| {
            let found = found.await;
            let _ = view.update_in(cx, |view, window, cx| {
                // It may have been saved meanwhile, which is what was noticed.
                let current = matches!(&view.state,
                    State::Open(open) if open.saving.is_none() && open.seen == expected);
                if current {
                    view.take(found, window, cx);
                }
            });
        })
        .detach();
    }

    fn take(&mut self, found: OnDisk, window: &mut Window, cx: &mut Context<Self>) {
        let State::Open(open) = &self.state else {
            return;
        };
        let changed = open.changed;
        match found {
            OnDisk::Same => {
                if matches!(self.notice, Some(Notice::Changed | Notice::Gone)) {
                    self.set_notice(None, cx);
                }
            }
            OnDisk::Changed(Some(document)) if !changed => self.reload(*document, window, cx),
            OnDisk::Changed(_) => self.set_notice(Some(Notice::Changed), cx),
            OnDisk::Gone => self.set_notice(Some(Notice::Gone), cx),
        }
    }

    /// Reads the file again, although the text here was changed. Only after
    /// asking. The text can be brought back with undo.
    pub(super) fn read_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let read = cx.background_spawn(async move { Document::open(&path) });
        self.opening = cx.spawn_in(window, async move |view, cx| {
            let opened = read.await;
            let _ = view.update_in(cx, |view, window, cx| match opened {
                Ok(document) => view.reload(document, window, cx),
                // The text here stays, and is all that is left of it.
                Err(error) => {
                    let notice = Notice::Unreadable(error.to_string().into());
                    view.set_notice(Some(notice), cx);
                }
            });
        });
    }

    /// Replaces the text, and stays where the user was in it.
    fn reload(&mut self, document: Document, window: &mut Window, cx: &mut Context<Self>) {
        let State::Open(open) = &mut self.state else {
            return;
        };
        let Document { text, form, seen } = document;
        (open.form, open.seen) = (form, seen);
        open.saved = text.as_str().into();
        self.editor.update(cx, |editor, cx| {
            let (position, scroll) = (editor.cursor_position(), editor.scroll_offset());
            editor.replace_all(text, window, cx);
            editor.set_cursor_position(position, window, cx);
            editor.set_scroll_offset(scroll, cx);
        });
        self.set_notice(None, cx);
        self.note_change(cx);
    }
}
