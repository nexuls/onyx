//! Folding files, and showing those that are folded because of their size.

use std::sync::Arc;

use gpui_kit::{AppContext as _, Context, Pixels, ScrollHandle};
use onyx_git::Diff;

use super::file::{FilePart, Large, Prepared};
use super::{DiffView, State, metrics};

impl DiffView {
    /// Folds a file or shows its lines, by its place in the diff.
    pub fn toggle(&mut self, file: usize, cx: &mut Context<Self>) {
        let State::Ready(page) = &mut self.state else {
            return;
        };
        let Some(part) = page.files.get_mut(file) else {
            return;
        };
        part.folded = !part.folded;
        // Its heading may have stayed in view while its start is far above.
        let heights = metrics::Heights::new(cx);
        let top = page.top(file, &heights);
        if part_is_above(&self.scroll, top) {
            self.scroll_to(top);
        }
        cx.notify();
    }

    /// Shows a file that was left folded because of its size.
    pub(crate) fn unfold_large(&mut self, file: usize, cx: &mut Context<Self>) {
        let State::Ready(page) = &mut self.state else {
            return;
        };
        let Some(part) = page.files.get_mut(file) else {
            return;
        };
        let diff = Diff {
            files: vec![Arc::clone(&part.file)],
            staged: None,
        };
        let tab = self.tab.get() as usize;
        let work = cx.background_spawn(async move { Prepared::all(diff, &[], Large::Shown, tab) });
        let task = cx.spawn(async move |view, cx| {
            let mut files = work.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                if let Some(prepared) = files.pop() {
                    view.replace(&prepared, cx);
                }
            });
        });
        part.prepare(task);
        cx.notify();
    }

    fn replace(&mut self, prepared: &Prepared, cx: &mut Context<Self>) {
        let lay = self.lay;
        if let State::Ready(page) = &mut self.state {
            // The diff may be another one by now.
            let mut parts = page.files.iter_mut();
            if let Some(part) = parts.find(|part| Arc::ptr_eq(&part.file, &prepared.file)) {
                *part = FilePart::new(prepared, None, lay);
                page.measure();
            }
        }
        cx.notify();
    }
}

fn part_is_above(scroll: &ScrollHandle, top: Pixels) -> bool {
    -scroll.offset().y > top
}
