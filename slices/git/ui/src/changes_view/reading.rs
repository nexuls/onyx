//! Finds the repository of a page, and reads the diff again when it is another one.

use gpui_kit::{Context, SharedString};
use onyx_git::{Compared, Comparison, DiffOf, GitError};

use super::{ChangesEvent, ChangesView, Layout, Source};
use crate::folder::Whereabouts;
use crate::repository_model::WasRead;
use crate::words;

impl ChangesView {
    pub(super) fn find_source(&mut self, cx: &mut Context<Self>) {
        match self.folder.read(cx).whereabouts() {
            Whereabouts::Unknown => {}
            Whereabouts::Nowhere => {
                self.source = None;
                self.fail("There is no repository in this folder any more.", cx);
            }
            Whereabouts::In(model) => {
                let known = self.source.as_ref();
                if known.is_some_and(|known| known.model == model) {
                    return;
                }
                let changes = cx.subscribe(&model, |view, _, _: &WasRead, cx| {
                    // Nothing can change a commit.
                    if view.of == DiffOf::Current {
                        view.outdated = true;
                        cx.notify();
                    }
                });
                self.source = Some(Source {
                    model,
                    _changes: changes,
                });
                self.outdated = true;
                cx.notify();
            }
        }
    }

    /// Reads the diff if it is another one by now. A page that is not on screen waits.
    pub(super) fn catch_up(&mut self, cx: &mut Context<Self>) {
        // One that is on its way goes first, or changes without an end would never
        // let one arrive.
        if !self.outdated || self.reading.is_some() {
            return;
        }
        let Some(source) = &self.source else {
            return;
        };
        self.outdated = false;
        let repository = source.model.read(cx).repository().clone();
        let (sender, answer) = async_channel::bounded(1);
        let comparison = Comparison::start(repository, self.of.clone(), move |compared| {
            // Fails when nobody waits any more.
            let _ = sender.send_blocking(compared);
        });
        self.reading = Some(cx.spawn(async move |view, cx| {
            let answer = answer.recv().await;
            drop(comparison);
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                view.reading = None;
                view.take(answer.unwrap_or(Err(GitError::Cancelled)), cx);
            });
        }));
    }

    fn take(&mut self, answer: Result<Option<Compared>, GitError>, cx: &mut Context<Self>) {
        match answer {
            Ok(Some(Compared { details, diff })) => {
                self.details = details;
                let diff = match &self.layout {
                    Layout::Only(path) => diff.only(path),
                    Layout::Below | Layout::List | Layout::Chosen => diff,
                };
                if diff.files.is_empty() && matches!(self.layout, Layout::Only(_)) {
                    self.fail("This file has no changes any more.", cx);
                    return;
                }
                self.diff.update(cx, |view, cx| view.show(diff, cx));
                cx.emit(ChangesEvent::TitleChanged);
            }
            Ok(None) => self.fail("This commit does not exist any more.", cx),
            Err(error) => {
                log::warn!("could not read a diff: {error}");
                self.fail(words::failure(&error), cx);
            }
        }
        cx.notify();
    }

    fn fail(&mut self, words: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.outdated = false;
        self.reading = None;
        self.diff.update(cx, |diff, cx| diff.fail(words, cx));
        cx.notify();
    }
}
