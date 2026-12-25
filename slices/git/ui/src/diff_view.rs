//! [`DiffView`]: changed files below each other, with the lines that changed.
//!
//! A change can have hundreds of thousands of lines, so everything that grows with
//! them happens once, off the UI thread. A frame only finds out which rows are in
//! sight and draws those.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, FocusHandle, Focusable, Pixels, ScrollHandle, SharedString, Task};
use onyx_git::{Columns, Comparison, Diff, DiffOf, Repository};

use self::file::{FilePart, Large, Prepared};
use self::inks::Inks;
use self::page::Page;

mod coloring;
mod file;
mod heading;
mod inks;
mod metrics;
mod page;
mod paint;
mod render;
mod row;
#[cfg(test)]
mod tests;
mod words;

/// Quicker answers never show that they are awaited.
const PATIENCE: Duration = Duration::from_millis(150);

/// Changed files below each other.
pub struct DiffView {
    state: State,
    /// What will be shown next, while it is read or prepared.
    next: Option<Task<()>>,
    columns: Columns,
    /// How far everything is scrolled. The lines are drawn above what it scrolls.
    scroll: ScrollHandle,
    /// The height of the last frame.
    height: Option<Pixels>,
    /// Kept, since working them out takes a while. Belong to one palette.
    inks: Option<Inks>,
    focus: FocusHandle,
}

enum State {
    /// The lines are being read or prepared.
    Loading(Loading),
    /// The words say why there is nothing to see.
    Failed(SharedString),
    Ready(Page),
}

/// Whether the user should hear that they have to wait. A quick answer would only
/// make the words flicker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loading {
    Quietly,
    Long,
}

impl Focusable for DiffView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DiffView {
    /// A view that waits for a diff.
    #[must_use]
    pub fn new(columns: Columns, cx: &mut Context<Self>) -> Self {
        let patience = cx.background_executor().timer(PATIENCE);
        cx.spawn(async move |view, cx| {
            patience.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                if let State::Loading(loading) = &mut view.state {
                    *loading = Loading::Long;
                    cx.notify();
                }
            });
        })
        .detach();
        Self {
            state: State::Loading(Loading::Quietly),
            next: None,
            columns,
            scroll: ScrollHandle::new(),
            height: None,
            inks: None,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    /// Reads a diff and shows it. Until it is there, what is on screen stays. A newer
    /// version of the same diff keeps what is folded, and its place.
    pub fn open(&mut self, repository: Repository, of: DiffOf, cx: &mut Context<Self>) {
        let (sender, answer) = async_channel::bounded(1);
        let comparison = Comparison::start(repository, of, move |compared| {
            // Fails when nobody waits any more.
            let _ = sender.send_blocking(compared);
        });
        self.next = Some(cx.spawn(async move |view, cx| {
            let answer = answer.recv().await;
            drop(comparison);
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| match answer {
                Ok(Ok(Some(compared))) => view.show(compared.diff, cx),
                Ok(Ok(None)) => view.fail("This commit does not exist any more.", cx),
                Ok(Err(error)) => {
                    log::warn!("could not read a diff: {error}");
                    view.fail(words::failure(&error), cx);
                }
                Err(_) => view.fail("The changes could not be read.", cx),
            });
        }));
    }

    /// Shows a diff that was read elsewhere, in the same way.
    pub fn show(&mut self, diff: Diff, cx: &mut Context<Self>) {
        let known = match &self.state {
            State::Ready(page) => page.sheets(),
            State::Loading(_) | State::Failed(_) => Vec::new(),
        };
        let work = cx.background_spawn(async move { Prepared::all(diff, &known, Large::Folded) });
        self.next = Some(cx.spawn(async move |view, cx| {
            let files = work.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| view.take(&files, cx));
        }));
    }

    /// Says why there is no diff.
    pub fn fail(&mut self, words: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.next = None;
        self.state = State::Failed(words.into());
        cx.notify();
    }

    fn take(&mut self, files: &[Prepared], cx: &mut Context<Self>) {
        let columns = self.columns;
        self.next = None;
        self.keep_place(cx, |view| {
            let nothing = State::Loading(Loading::Quietly);
            let old = match std::mem::replace(&mut view.state, nothing) {
                State::Ready(page) => page.files,
                State::Loading(_) | State::Failed(_) => Vec::new(),
            };
            view.state = State::Ready(Page::new(files, old, columns));
        });
    }

    /// Whether the diff is on screen, or the reason why there is none.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.next.is_none() && !matches!(self.state, State::Loading(_))
    }

    /// How the lines are laid out.
    #[must_use]
    pub const fn columns(&self) -> Columns {
        self.columns
    }

    /// Lays the lines out in another way. What was at the top stays there.
    pub fn set_columns(&mut self, columns: Columns, cx: &mut Context<Self>) {
        if self.columns == columns {
            return;
        }
        self.columns = columns;
        self.keep_place(cx, |view| {
            if let State::Ready(page) = &mut view.state {
                page.lay_out(columns);
            }
        });
    }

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
        let work = cx.background_spawn(async move { Prepared::all(diff, &[], Large::Shown) });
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
        let columns = self.columns;
        if let State::Ready(page) = &mut self.state {
            // The diff may be another one by now.
            let mut parts = page.files.iter_mut();
            if let Some(part) = parts.find(|part| Arc::ptr_eq(&part.file, &prepared.file)) {
                *part = FilePart::new(prepared, None, columns);
                page.measure();
            }
        }
        cx.notify();
    }

    /// Changes the page, and scrolls so that the line at the top is there again.
    fn keep_place(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Self)) {
        let heights = metrics::Heights::new(cx);
        let from = -self.scroll.offset().y;
        let place = match &self.state {
            State::Ready(page) => page.place_at(from, &heights),
            State::Loading(_) | State::Failed(_) => None,
        };
        change(self);
        if let (State::Ready(page), Some(place)) = (&self.state, place) {
            let top = page.find(&place, &heights).unwrap_or(Pixels::ZERO);
            self.scroll_to(top);
        }
        cx.notify();
    }

    fn scroll_to(&self, top: Pixels) {
        let across = self.scroll.offset().x;
        self.scroll.set_offset(gpui_kit::point(across, -top));
    }
}

fn part_is_above(scroll: &ScrollHandle, top: Pixels) -> bool {
    -scroll.offset().y > top
}
