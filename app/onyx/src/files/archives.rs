//! Archives in tabs: what is taken out of one is shown beside it, or goes to a job.

use gpui_kit::{Context, Entity, Window};
use onyx_archive_ui::{ArchiveEvent, ArchiveView};
use onyx_core::AbsPath;

use super::{Files, FilesEvent};
use crate::own_app::View;

impl Files {
    pub(super) fn on_archive_event(
        &mut self,
        view: &Entity<ArchiveView>,
        event: &ArchiveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ArchiveEvent::FileTaken(copy) => {
                // The copy is gone with this tab, so nothing may take its place now.
                let mut tabs = self.tabs(cx).into_iter();
                if let Some(tab) = tabs.find(|tab| tab.read(cx).archive() == Some(view)) {
                    Self::keep(&tab, cx);
                }
                self.open_file(copy.clone(), window, cx);
            }
            ArchiveEvent::ExtractWanted(_) | ArchiveEvent::CopyWanted(_) => {
                cx.emit(FilesEvent::ArchiveWants(event.clone()));
            }
        }
    }

    /// Shows what is in a file, whatever usually opens it.
    pub(crate) fn look_inside(
        &mut self,
        file: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_in(View::Archive, file, window, cx);
    }
}
