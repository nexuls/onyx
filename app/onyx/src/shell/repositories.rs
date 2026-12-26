//! Does for repositories what their slice cannot: asks, tells, and remembers.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Window};
use onyx_core::{AbsPath, NonEmpty};
use onyx_git::{Amendment, Discarded, Discarding, Programs};
use onyx_git_ui::{Repositories, RepositoriesEvent, Restorer, Wanted};
use onyx_transfer::{Discard, Originals, Request, Unwanted};

use super::Shell;
use super::dialog::Content;
use crate::amending::{AmendingAnswer, AmendingView};
use crate::tab::name_of;
use crate::trust::{TrustAnswer, TrustView};

impl Shell {
    /// Keeps how git is shown for the next start.
    pub(super) fn remember_git(
        &mut self,
        repositories: &Entity<Repositories>,
        cx: &mut Context<Self>,
    ) {
        let looks = repositories.read(cx).looks();
        self.memory
            .update(cx, |memory, cx| memory.remember_git(looks, cx));
    }

    pub(super) fn on_repositories_event(
        &mut self,
        repositories: &Entity<Repositories>,
        event: &RepositoriesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            RepositoriesEvent::KnownChanged => {
                let known = repositories.read(cx).known().clone();
                self.memory
                    .update(cx, |memory, cx| memory.remember_repositories(known, cx));
            }
            RepositoriesEvent::Failed { title, reason } => {
                self.transfers.update(cx, |model, cx| {
                    model.report(title.as_ref(), reason.as_ref(), cx);
                });
            }
            RepositoriesEvent::AmendingDoubted { root, amendment } => {
                self.ask_before_amending(root.clone(), amendment, window, cx);
            }
            RepositoriesEvent::TrustWanted {
                root,
                programs,
                wanted,
            } => self.ask_for_trust(root.clone(), programs, wanted.clone(), window, cx),
            RepositoriesEvent::DiscardWanted {
                root,
                files,
                restorer,
            } => self.discard(root, files, restorer.clone(), cx),
        }
    }

    /// Nothing has run yet. Without a clear yes, nothing will.
    fn ask_for_trust(
        &mut self,
        root: AbsPath,
        programs: &Programs,
        wanted: Wanted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.new(|cx| TrustView::new(name_of(&root), programs, cx));
        if !self.questions.read(cx).asks() {
            view.update(cx, |view, cx| view.focus(window, cx));
        }
        let mut waiting = Some((programs.clone(), wanted));
        let events = cx.subscribe_in(&view, window, move |shell, _, answer, window, cx| {
            shell.close_dialog(window, cx);
            // The dialog can still be pressed while it fades out.
            if let (TrustAnswer::Allow, Some((programs, wanted))) = (answer, waiting.take()) {
                shell.repositories.update(cx, |repositories, cx| {
                    repositories.trust(&root, programs, wanted, cx);
                });
            }
        });
        self.show_dialog(Content::Trust(view), events, window, cx);
    }

    /// The changes go the way of every deleted file, so they can come back in the same way.
    fn discard(
        &self,
        root: &AbsPath,
        files: &Discarding,
        restorer: Restorer,
        cx: &mut Context<Self>,
    ) {
        let files = files.files().iter().map(|file| match file {
            Discarded::New(path) => Unwanted::New(path.in_folder(root)),
            Discarded::Changed(path) => Unwanted::Changed(path.in_folder(root)),
            Discarded::Missing(path) => Unwanted::Missing(path.in_folder(root)),
        });
        let originals = Originals::new(move |paths| restorer.restore(paths));
        if let Some(files) = NonEmpty::from_items(files) {
            let request = Request::Discard(Discard::new(files, originals));
            self.transfers
                .update(cx, |model, cx| model.run(request, cx));
        }
    }

    /// The commit is as it was, and stays so without a clear yes.
    fn ask_before_amending(
        &mut self,
        root: AbsPath,
        amendment: &Amendment,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.new(|cx| AmendingView::new(amendment.clone(), cx));
        if !self.questions.read(cx).asks() {
            view.update(cx, |view, cx| view.focus(window, cx));
        }
        let mut wanted = Some(amendment.clone());
        let events = cx.subscribe_in(&view, window, move |shell, _, answer, window, cx| {
            shell.close_dialog(window, cx);
            if let (AmendingAnswer::Replace, Some(amendment)) = (answer, wanted.take()) {
                shell.repositories.update(cx, |repositories, cx| {
                    repositories.amend_published(&root, amendment, cx);
                });
            }
        });
        self.show_dialog(Content::Amending(view), events, window, cx);
    }
}
