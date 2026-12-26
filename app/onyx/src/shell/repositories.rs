//! Does for repositories what their slice cannot: asks, tells, and remembers.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Window};
use onyx_core::{AbsPath, NonEmpty};
use onyx_git::{Discarded, Discarding, Programs};
use onyx_git_ui::{Next, Repositories, RepositoriesEvent, Restorer, Wanted};
use onyx_transfer::{Discard, Originals, Request, Unwanted};

use super::Shell;
use super::closing::Leaving;
use super::dialog::Content;
use crate::doubt::{Doubt, DoubtAnswer, DoubtView};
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
                let (root, wanted) = (root.clone(), amendment.clone());
                let go_on = move |all: &mut Repositories, cx: &mut Context<Repositories>| {
                    all.amend_published(&root, wanted, cx);
                };
                self.ask_first(Doubt::amending(amendment), go_on, window, cx);
            }
            RepositoriesEvent::DeletingDoubted {
                root,
                deletion,
                commits,
            } => {
                let doubt = Doubt::deleting(deletion, commits);
                let (root, wanted) = (root.clone(), deletion.clone());
                let go_on = move |all: &mut Repositories, cx: &mut Context<Repositories>| {
                    all.delete_with_commits(&root, wanted, cx);
                };
                self.ask_first(doubt, go_on, window, cx);
            }
            RepositoriesEvent::DroppingDoubted { root, stash } => {
                let doubt = Doubt::dropping(stash);
                let (root, stash) = (root.clone(), stash.clone());
                let go_on = move |all: &mut Repositories, cx: &mut Context<Repositories>| {
                    all.drop_stash(&root, &stash, cx);
                };
                self.ask_first(doubt, go_on, window, cx);
            }
            RepositoriesEvent::Asked { root, question } => {
                let doubt = Doubt::asking(question);
                let (root, next) = (root.clone(), question.clone().agreed());
                let go_on =
                    move |shell: &mut Self, window: &mut Window, cx: &mut Context<Self>| match next
                    {
                        Next::Act(action) => shell
                            .repositories
                            .update(cx, |all, cx| all.go_on(&root, action, cx)),
                        Next::Terminal => shell
                            .files
                            .update(cx, |files, cx| files.open_shell(root, window, cx)),
                    };
                self.ask(doubt, go_on, window, cx);
            }
            RepositoriesEvent::FilesWillChange { root, action } => {
                let change = Leaving::Files(root.clone(), action.clone());
                if !self.ask_before(change.clone(), window, cx) {
                    self.leave(&change, window, cx);
                }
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

    /// Nothing has happened, and nothing will without a clear yes.
    fn ask_first(
        &mut self,
        doubt: Doubt,
        go_on: impl FnOnce(&mut Repositories, &mut Context<Repositories>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let go_on = |shell: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
            shell.repositories.update(cx, go_on);
        };
        self.ask(doubt, go_on, window, cx);
    }

    /// The same, whoever does it then.
    fn ask(
        &mut self,
        doubt: Doubt,
        go_on: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.new(|cx| DoubtView::new(doubt, cx));
        if !self.questions.read(cx).asks() {
            view.update(cx, |view, cx| view.focus(window, cx));
        }
        let mut waiting = Some(go_on);
        let events = cx.subscribe_in(&view, window, move |shell, _, answer, window, cx| {
            shell.close_dialog(window, cx);
            // The dialog can still be pressed while it fades out.
            if let (DoubtAnswer::GoOn, Some(go_on)) = (answer, waiting.take()) {
                go_on(shell, window, cx);
            }
        });
        self.show_dialog(Content::Doubt(view), events, window, cx);
    }
}
