//! Archives in a reader: the same list as in a tab, but nothing is taken out here (PRV-10).

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Window};
use onyx_archive_ui::{ArchiveView, Around as Place};
use onyx_core::AbsPath;

use super::Reader;
use super::coming::Next;

pub(super) struct Inside {
    pub(super) view: Entity<ArchiveView>,
}

impl Reader {
    /// Whether this archive is on screen already. Then it is looked at again if it changed.
    pub(super) fn has_archive(&self, path: &AbsPath, window: &Window, cx: &mut App) -> bool {
        let archive = self.archive.as_ref();
        let Some(archive) = archive.filter(|it| it.view.read(cx).path() == path) else {
            return false;
        };
        let view = archive.view.clone();
        view.update(cx, |view, cx| view.look_again(window, cx));
        true
    }

    pub(super) fn look_inside(
        &mut self,
        path: AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.new(|cx| ArchiveView::new(path, Place::Files, window, cx));
        let seen = cx.observe_in(&view, window, |reader, view, window, cx| {
            if view.read(cx).is_settled() {
                reader.arrive(window, cx);
            }
        });
        let archive = Inside { view };
        self.coming = Some(Next::Archive {
            archive,
            _seen: seen,
        });
    }
}
