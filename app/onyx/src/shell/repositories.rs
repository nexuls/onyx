//! Does for repositories what their slice cannot: asks, tells, and remembers.

use gpui_kit::{Context, Entity, Window};
use onyx_git_ui::{Repositories, RepositoriesEvent};

use super::Shell;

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
        _: &mut Window,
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
            // Nothing has run. Until there is a question, nothing will.
            RepositoriesEvent::TrustWanted { .. } => {
                let reason = "This repository has programs of its own that git would start.";
                self.transfers.update(cx, |model, cx| {
                    model.report("Nothing was done", reason, cx);
                });
            }
        }
    }
}
