//! [`Page`]: a file that is only looked at, on the card and beside the files of a dialog.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Window, div};
use onyx_browse_ui::BrowseView;
use onyx_preview_ui::{GlanceView, Looked};
use onyx_ui::tokens::space;

/// With some air around whatever does not fill its place.
pub(super) struct Page(Entity<GlanceView>);

impl Page {
    pub(super) fn new(glance: Entity<GlanceView>, cx: &mut Context<Self>) -> Self {
        // Whether it fills its place is known once the file was read.
        cx.observe(&glance, |_, _, cx| cx.notify()).detach();
        Self(glance)
    }

    /// Shows a file. The same one again is looked at anew.
    pub(super) fn show(&self, looked: &Looked, cx: &mut Context<Self>) {
        let (path, category) = (looked.path.clone(), looked.category);
        self.0
            .update(cx, |glance, cx| glance.show(path, category, cx));
    }

    pub(super) fn forget(&self, cx: &mut Context<Self>) {
        self.0.update(cx, GlanceView::forget);
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .when(!self.0.read(cx).fills_all(), |it| it.p(space::MEDIUM))
            .child(self.0.clone())
    }
}

/// The file that Enter would take.
pub(super) fn in_question(files: &BrowseView) -> Option<Looked> {
    let row = files.in_question()?;
    Some(Looked {
        path: files.folder().join(&row.name),
        category: row.category,
        modified: row.modified,
    })
}
