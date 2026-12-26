//! Deletes a branch with commits that nothing else has, once the user has seen which.

use gpui_kit::Context;
use onyx_core::AbsPath;
use onyx_git::{Action, BranchDeletion};

use super::Repositories;

impl Repositories {
    /// The user agrees to lose the commits of a branch.
    pub fn delete_with_commits(
        &self,
        root: &AbsPath,
        deletion: BranchDeletion,
        cx: &mut Context<Self>,
    ) {
        if let Some(model) = self.model(root) {
            let action = Action::DeleteBranch(deletion.with_its_commits());
            model.update(cx, |model, cx| model.act(action, cx));
        }
    }
}
