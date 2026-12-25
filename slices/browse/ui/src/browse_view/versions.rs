//! What version control says about the folder. The app hands it in, since this slice
//! does not know where it comes from.

use gpui_kit::{Context, SharedString};
use onyx_core::{EntryName, Mark, Versions};

use super::BrowseView;

impl BrowseView {
    /// Marks changed files and names the branch. `None` where there is no repository.
    pub fn set_versions(&mut self, versions: Option<Versions>, cx: &mut Context<Self>) {
        self.versions = versions;
        cx.notify();
    }

    /// The mark of an entry, if something happened to it.
    #[must_use]
    pub fn mark(&self, name: &EntryName) -> Option<Mark> {
        let versions = self.versions.as_ref()?;
        versions.marks.of(&self.folder().join(name))
    }

    /// The branch, as in the line below the files.
    #[must_use]
    pub fn branch(&self) -> Option<SharedString> {
        let versions = self.versions.as_ref()?;
        Some(versions.branch.clone().into())
    }
}
