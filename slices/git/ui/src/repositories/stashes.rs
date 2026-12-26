//! Drops what was put aside, once the user has agreed to lose it.

use gpui_kit::Context;
use onyx_core::AbsPath;
use onyx_git::{Action, ConfirmedDrop, Stash};

use super::{Repositories, RepositoriesEvent};

impl Repositories {
    /// The user wants to lose a stash, and has to be asked.
    pub(crate) fn doubt_drop(root: AbsPath, stash: Stash, cx: &mut Context<Self>) {
        cx.emit(RepositoriesEvent::DroppingDoubted { root, stash });
    }

    /// The user agrees to lose it.
    pub fn drop_stash(&self, root: &AbsPath, stash: &Stash, cx: &mut Context<Self>) {
        if let Some(model) = self.model(root) {
            let action = Action::DropStash(ConfirmedDrop::by_the_user(stash));
            model.update(cx, |model, cx| model.act(action, cx));
        }
    }
}
