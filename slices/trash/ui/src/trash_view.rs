//! [`TrashView`]: follows the trash, and turns keys and clicks into choices.

use gpui_kit::{
    App, Context, EventEmitter, FocusHandle, Focusable, Modifiers, ScrollStrategy, SharedString,
    Task, UniformListScrollHandle, Window,
};
use onyx_core::{AbsPath, NonEmpty};
use onyx_trash::{Choice, Feed, Source, TrashEntry, TrashList, TrashedItem};

/// What the user wants. The app does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrashEvent {
    /// Put these back where they were.
    RestoreWanted(NonEmpty<TrashedItem>),
    /// Delete these for good. The user was not asked yet.
    EraseWanted(NonEmpty<TrashedItem>),
    /// The user is done.
    Closed,
}

/// The trash on screen.
pub struct TrashView {
    pub(crate) list: TrashList,
    /// Whether the drives of this computer have answered.
    pub(crate) ready: bool,
    /// Shortens the paths below it.
    pub(crate) home: Option<AbsPath>,
    feed: Feed,
    pub(crate) scroll: UniformListScrollHandle,
    /// All of the view, which keeps the keys from what lies behind it.
    pub(crate) focus: FocusHandle,
    pub(crate) list_focus: FocusHandle,
    _updates: Task<()>,
}

impl EventEmitter<TrashEvent> for TrashView {}

impl Focusable for TrashView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.list_focus.clone()
    }
}

impl TrashView {
    /// Shows what is in the trash, and follows it as long as it is open.
    #[must_use]
    pub fn new(source: &Source, home: Option<AbsPath>, cx: &mut Context<Self>) -> Self {
        // Only the latest state matters.
        let (sender, news) = async_channel::bounded(1);
        let feed = Feed::open(source, move |entries| {
            let _ = sender.force_send(entries);
        });
        let updates = cx.spawn(async move |view, cx| {
            while let Ok(entries) = news.recv().await {
                if view.update(cx, |view, cx| view.show(entries, cx)).is_err() {
                    return;
                }
            }
        });
        Self {
            list: TrashList::default(),
            ready: false,
            home,
            feed,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            list_focus: cx.focus_handle().tab_stop(true),
            _updates: updates,
        }
    }

    fn show(&mut self, entries: Vec<TrashEntry>, cx: &mut Context<Self>) {
        self.list.update(entries);
        self.ready = true;
        cx.notify();
    }

    /// Whether everything that answers at once is listed.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        self.ready
    }

    /// Looks again, for when files were thrown away. The first ones make the
    /// folder that could be watched.
    pub fn refresh(&self) {
        self.feed.refresh();
    }

    /// Gives the keys to the list.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.list_focus, cx);
    }

    pub(crate) fn step(&mut self, by: isize, choice: Choice, cx: &mut Context<Self>) {
        self.list.step(by, choice);
        self.scroll
            .scroll_to_item(self.list.cursor(), ScrollStrategy::Nearest);
        cx.notify();
    }

    pub(crate) fn choose_all(&mut self, cx: &mut Context<Self>) {
        self.list.choose_all();
        cx.notify();
    }

    pub(crate) fn click(&mut self, position: usize, held: Modifiers, cx: &mut Context<Self>) {
        let choice = if held.shift {
            Choice::Range
        } else if held.secondary(cx) {
            Choice::Toggle
        } else {
            Choice::Only
        };
        self.list.choose(position, choice);
        cx.notify();
    }

    pub(crate) fn restore(&self, cx: &mut Context<Self>) {
        if let Some(items) = self.list.chosen() {
            cx.emit(TrashEvent::RestoreWanted(items));
        }
    }

    pub(crate) fn erase(&self, cx: &mut Context<Self>) {
        if let Some(items) = self.list.chosen() {
            cx.emit(TrashEvent::EraseWanted(items));
        }
    }

    /// Means what is listed now, and nothing that arrives later.
    pub(crate) fn empty(&self, cx: &mut Context<Self>) {
        if let Some(items) = self.list.all() {
            cx.emit(TrashEvent::EraseWanted(items));
        }
    }

    /// One line about what is there or chosen.
    #[must_use]
    pub fn status(&self) -> SharedString {
        let count = |count: usize| match count {
            1 => "1 item".to_owned(),
            count => format!("{count} items"),
        };
        match self.list.chosen() {
            Some(chosen) => format!("{} selected", count(chosen.count())).into(),
            None => count(self.list.entries().len()).into(),
        }
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests;
