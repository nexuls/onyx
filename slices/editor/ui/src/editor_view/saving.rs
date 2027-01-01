//! Writes the text to its file, and says what came of it.

use async_channel::Sender;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Task, Window};
use onyx_editor::{SaveError, Saving, save};

use super::notice::Notice;
use super::{EditorEvent, EditorView, State};

impl EditorView {
    /// Saves the text, if it is still the file that was read. Tells whether it is
    /// safe on the disk now. If not, the view shows why.
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        self.tidy(window, cx);
        self.write(false, window, cx)
    }

    /// Saves the text whatever the file has become. Only after asking.
    pub(super) fn save_regardless(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tidy(window, cx);
        self.write(true, window, cx).detach();
    }

    /// Changes to an encoding that has every character, and saves.
    pub(super) fn save_in_utf8(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let State::Open(open) = &mut self.state {
            open.form = open.form.in_utf8();
            self.save(window, cx).detach();
        }
    }

    pub(super) fn write(
        &mut self,
        regardless: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        if matches!(self.notice, Some(Notice::Altered)) {
            return Task::ready(false);
        }
        let State::Open(open) = &mut self.state else {
            return Task::ready(false);
        };
        // The second of two has to know what the first one leaves behind.
        if let Some(earlier) = open.saving.clone() {
            return cx.spawn_in(window, async move |view, cx| {
                // Nothing is ever sent. It ends when the first one is over.
                let _ = earlier.recv().await;
                let next =
                    view.update_in(cx, |view, window, cx| view.write(regardless, window, cx));
                match next {
                    Ok(next) => next.await,
                    Err(_) => false,
                }
            });
        }
        let (busy, over) = async_channel::bounded(1);
        open.saving = Some(over);
        cx.notify();
        let saving = if regardless {
            Saving::Regardless
        } else {
            Saving::Expecting(open.seen.clone())
        };
        let (path, form) = (self.path.clone(), open.form);
        // The user may go on typing, so this is what is being saved.
        let text = self.editor.read(cx).text().clone();
        let content = text.clone();
        let saved =
            cx.background_spawn(async move { save(&path, form, &content.to_string(), &saving) });
        cx.spawn_in(window, async move |view, cx| {
            let saved = saved.await;
            let done = saved.is_ok();
            drop::<Sender<()>>(busy);
            // Fails when the tab has been closed.
            let _ = view.update(cx, |view, cx| {
                let State::Open(open) = &mut view.state else {
                    return;
                };
                open.saving = None;
                match saved {
                    Ok(seen) => {
                        open.seen = seen;
                        open.saved = text;
                        view.notice = None;
                        cx.emit(EditorEvent::UnsavedChanged);
                        cx.emit(EditorEvent::Saved);
                    }
                    Err(error) => view.notice = Some(notice(error)),
                }
                view.note_change(cx);
            });
            done
        })
    }
}

fn notice(error: SaveError) -> Notice {
    match error {
        SaveError::Changed => Notice::Changed,
        SaveError::Gone => Notice::Gone,
        SaveError::Unwritable(error) => Notice::Unwritable(error),
        error @ SaveError::Failed(_) => Notice::Failed(error.to_string().into()),
    }
}
