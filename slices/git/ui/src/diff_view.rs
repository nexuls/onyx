//! [`DiffView`]: changed files below each other, with the lines that changed.
//!
//! A change can have hundreds of thousands of lines, so everything that grows with
//! them happens once, off the UI thread. A frame only finds out which rows are in
//! sight and draws those.

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, Pixels, ScrollHandle, SharedString,
    Task,
};
use onyx_core::Within;
use onyx_git::{Area, Changed, ChosenLines, Diff, Looks, RepoPath};
use onyx_ui::ActiveSettings as _;

use self::chosen::Chosen;
use self::file::{Large, Lay, Prepared};
use self::inks::Inks;
use self::moving::Stop;
use self::page::Page;

mod choosing;
mod chosen;
mod coloring;
mod file;
mod folding;
mod heading;
mod inks;
mod metrics;
mod moving;
mod page;
mod paint;
mod place;
mod render;
mod row;
mod staging;
#[cfg(test)]
mod tests;
mod words;

/// How the files of a diff are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrangement {
    /// All below each other, as on a page.
    Below,
    /// One at a time, beside a list of them.
    Beside,
}

/// What happened in a diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffEvent {
    /// Another diff is on screen, or none.
    Shown,
    /// Another file is on screen, among those of the same diff.
    FileShown,
    /// The user wants to work with a file.
    FileWanted(RepoPath),
    /// The user wants to stage lines, or to take them back.
    LinesWanted(ChosenLines),
    /// The same with all of a file.
    StagingWanted(Area, RepoPath),
}

/// A file of a diff, which can have one part that is staged and one that is not.
pub(crate) type FileKey = (Area, RepoPath);

/// Changed files below each other, or one of them.
pub struct DiffView {
    state: State,
    arrangement: Arrangement,
    /// The files, as a list shows them.
    changed: Vec<Changed>,
    /// The file to show as soon as it is there.
    wanted: Option<FileKey>,
    /// Where the keys went, if nothing was scrolled since then.
    stop: Option<Stop>,
    chosen: Option<Chosen>,
    /// What the user wants to stage, until there is a newer diff.
    wanted_lines: Vec<ChosenLines>,
    /// The next diff is about something else, so nothing of this one is kept.
    fresh: bool,
    /// What will be shown next, while it is read or prepared.
    next: Option<Task<()>>,
    lay: Lay,
    /// How wide tabs are.
    tab: Within<1, 8>,
    /// How far everything is scrolled. The lines are drawn above what it scrolls.
    scroll: ScrollHandle,
    /// Where the last frame was.
    bounds: Option<Bounds<Pixels>>,
    /// Kept, since working them out takes a while. Belong to one palette.
    inks: Option<Inks>,
    focus: FocusHandle,
}

enum State {
    /// The lines are being read or prepared.
    Loading,
    /// The words say why there is nothing to see.
    Failed(SharedString),
    Ready(Page),
}

impl EventEmitter<DiffEvent> for DiffView {}

impl Focusable for DiffView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DiffView {
    /// A view that waits for a diff.
    #[must_use]
    pub fn new(arrangement: Arrangement, cx: &mut Context<Self>) -> Self {
        let looks: Looks = cx.settings();
        Self {
            state: State::Loading,
            arrangement,
            changed: Vec::new(),
            wanted: None,
            stop: None,
            chosen: None,
            wanted_lines: Vec::new(),
            fresh: false,
            next: None,
            lay: Lay {
                columns: looks.columns,
                wrap: None,
            },
            tab: looks.tab,
            scroll: ScrollHandle::new(),
            bounds: None,
            inks: None,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    /// Shows a diff. Until it is prepared, what is on screen stays. A newer version of
    /// the same diff keeps what is folded, and its place.
    pub fn show(&mut self, diff: Diff, cx: &mut Context<Self>) {
        let known = match &self.state {
            State::Ready(page) => page.sheets(),
            State::Loading | State::Failed(_) => Vec::new(),
        };
        let tab = self.tab.get() as usize;
        let work = cx.background_spawn(async move {
            let changed = diff.changed();
            (changed, Prepared::all(diff, &known, Large::Folded, tab))
        });
        self.next = Some(cx.spawn(async move |view, cx| {
            let (changed, files) = work.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| view.take(changed, &files, cx));
        }));
    }

    /// Says that the next diff is about something else. It begins at its start, and what is
    /// on screen goes at once.
    pub(crate) fn begin_anew(&mut self, cx: &mut Context<Self>) {
        self.fresh = true;
        self.next = None;
        self.state = State::Loading;
        cx.notify();
    }

    /// The next diff begins at this file.
    pub(crate) fn begin_at(&mut self, file: FileKey) {
        self.wanted = Some(file);
    }

    /// Says why there is no diff.
    pub fn fail(&mut self, words: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.next = None;
        self.state = State::Failed(words.into());
        self.changed.clear();
        cx.emit(DiffEvent::Shown);
        cx.notify();
    }

    fn take(&mut self, changed: Vec<Changed>, files: &[Prepared], cx: &mut Context<Self>) {
        let lay = self.lay;
        self.next = None;
        self.wanted_lines.clear();
        let fresh = std::mem::take(&mut self.fresh);
        let on_screen = self.file_on_screen().filter(|_| !fresh);
        self.changed = changed;
        self.keep_place(cx, |view| {
            let nothing = State::Loading;
            let old = match std::mem::replace(&mut view.state, nothing) {
                State::Ready(page) => page.files,
                State::Loading | State::Failed(_) => Vec::new(),
            };
            let mut page = Page::new(files, old, lay);
            if view.arrangement == Arrangement::Beside {
                page.only = Some(on_screen.map_or(0, |file| view.nearest(&file)));
            }
            view.state = State::Ready(page);
        });
        if fresh {
            self.stop = None;
            self.chosen = None;
            self.scroll_to(Pixels::ZERO);
        }
        if let Some(file) = self.wanted.take() {
            self.show_file(&file, cx);
        }
        cx.emit(DiffEvent::Shown);
    }

    /// The files of the diff, as a list shows them.
    #[must_use]
    pub fn changed(&self) -> &[Changed] {
        &self.changed
    }

    /// How its lines are laid out.
    #[cfg(test)]
    pub(crate) const fn columns(&self) -> onyx_git::Columns {
        self.lay.columns
    }

    /// Whether the diff is on screen, or the reason why there is none.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        self.next.is_none() && !matches!(self.state, State::Loading)
    }

    /// Lays the lines out as the settings say. False if the diff has to be shown again for
    /// that, because its text was prepared for others.
    pub fn follow_looks(&mut self, cx: &mut Context<Self>) -> bool {
        let looks: Looks = cx.settings();
        // How many letters fit is only known when it is drawn.
        let wrap = self.lay.wrap.filter(|_| looks.wraps);
        let columns = looks.columns;
        self.lay_out(Lay { columns, wrap }, cx);
        cx.notify();
        std::mem::replace(&mut self.tab, looks.tab) == looks.tab
    }

    /// What was at the top stays there.
    fn lay_out(&mut self, lay: Lay, cx: &mut Context<Self>) {
        if self.lay == lay {
            return;
        }
        self.lay = lay;
        // Its rows are others now.
        self.chosen = None;
        self.keep_place(cx, |view| {
            if let State::Ready(page) = &mut view.state {
                page.lay_out(lay);
            }
        });
    }

    /// Changes the page, and scrolls so that the line at the top is there again.
    fn keep_place(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Self)) {
        let heights = metrics::Heights::new(cx);
        let offset = self.scroll.offset().y;
        let stop = self.stop.take().filter(|stop| stop.offset == offset);
        let (place, stop) = match &self.state {
            State::Ready(page) => {
                let stop = stop.map(|stop| page.top_of(stop.place, &heights));
                let stop = stop.and_then(|stop| page.place_at(stop, &heights));
                (page.place_at(-offset, &heights), stop)
            }
            State::Loading | State::Failed(_) => (None, None),
        };
        change(self);
        if let (State::Ready(page), Some(place)) = (&self.state, place) {
            let stop = stop.and_then(|stop| page.position_of(&stop));
            self.scroll_within(page.find(&place, &heights), &heights);
            let offset = self.scroll.offset().y;
            self.stop = stop.map(|place| Stop { place, offset });
        }
        cx.notify();
    }

    fn scroll_to(&self, top: Pixels) {
        let across = self.scroll.offset().x;
        self.scroll.set_offset(gpui_kit::point(across, -top));
    }
}
