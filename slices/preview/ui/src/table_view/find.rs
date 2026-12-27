//! Finds words in all cells of the sheet on screen, in the order in which the rows are shown.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Focusable as _, SharedString, Subscription, Task, Window};
use onyx_preview::{Cell, find_cells};

use super::TableView;

/// Nothing is searched while somebody still types.
const REST: Duration = Duration::from_millis(150);

pub(super) struct Find {
    pub(super) input: Entity<InputState>,
    /// What was searched last.
    wanted: SharedString,
    hits: Arc<Vec<Cell>>,
    /// The number of the one that was shown last.
    current: Option<usize>,
    /// Set until all cells were looked at. Dropping it ends that.
    searching: Option<Searching>,
    _events: Subscription,
}

struct Searching {
    /// Whoever searches looks whether it still exists.
    _wanted: Arc<()>,
    _task: Task<()>,
}

/// Which place comes next.
#[derive(Clone, Copy)]
pub(super) enum Towards {
    End,
    Start,
}

impl Find {
    pub(super) fn has_hits(&self) -> bool {
        !self.hits.is_empty()
    }

    pub(super) fn words(&self, cx: &gpui_kit::App) -> SharedString {
        let count = self.hits.len();
        if self.searching.is_some() {
            "Searching…".into()
        } else if self.input.read(cx).value().trim().is_empty() {
            "".into()
        } else if count == 0 {
            "Not found".into()
        } else {
            let current = self.current.map_or(0, |current| current + 1);
            format!("{current} of {count}").into()
        }
    }
}

impl TableView {
    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(find) = &self.find {
            window.focus(&find.input.focus_handle(cx), cx);
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find in the table"));
        window.focus(&input.focus_handle(cx), cx);
        let events = cx.subscribe(&input, |view, _, event, cx| match event {
            InputEvent::Change => {
                // Enter reports the same words once more.
                let is_new = |find: &Find| find.input.read(cx).value() != find.wanted;
                if view.find.as_ref().is_some_and(is_new) {
                    view.search(cx);
                }
            }
            InputEvent::PressEnter { shift: true, .. } => view.find_next(Towards::Start, cx),
            InputEvent::PressEnter { .. } => view.find_next(Towards::End, cx),
            InputEvent::Focus | InputEvent::Blur => {}
        });
        self.find = Some(Find {
            input,
            wanted: SharedString::default(),
            hits: Arc::default(),
            current: None,
            searching: None,
            _events: events,
        });
        cx.notify();
    }

    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find = None;
        self.mark(cx);
        window.focus(&self.focus_handle(cx), cx);
        cx.notify();
    }

    /// Begins again, with what is in the field and on screen now.
    pub(super) fn search(&mut self, cx: &mut Context<Self>) {
        let (Some(find), Some(grid)) = (&mut self.find, &self.grid) else {
            return;
        };
        (find.hits, find.current, find.searching) = (Arc::default(), None, None);
        let words = find.input.read(cx).value();
        find.wanted = words.clone();
        if !words.trim().is_empty() {
            let grid = grid.state.read(cx).delegate();
            let (sheet, titles, rows) = (Arc::clone(grid.sheet()), grid.titles(), grid.rows());
            let wanted = Arc::new(());
            let still = Arc::downgrade(&wanted);
            let task = cx.spawn(async move |view, cx| {
                cx.background_executor().timer(REST).await;
                let found = cx.background_spawn(async move {
                    let found = find_cells(&sheet, &words, || still.strong_count() > 0);
                    match rows {
                        Some(rows) => on_screen(found, titles, &rows),
                        None => found,
                    }
                });
                let found = found.await;
                let _ = view.update(cx, |view: &mut Self, cx| view.take_found(found, cx));
            });
            find.searching = Some(Searching {
                _wanted: wanted,
                _task: task,
            });
        }
        self.mark(cx);
        cx.notify();
    }

    fn take_found(&mut self, found: Vec<Cell>, cx: &mut Context<Self>) {
        let first = self.first_in_sight(cx);
        if let Some(find) = &mut self.find {
            find.searching = None;
            let next = found.partition_point(|cell| cell.row < first);
            find.current = found.get(next).map(|_| next).or(found.first().map(|_| 0));
            find.hits = Arc::new(found);
        }
        self.show_hit(cx);
    }

    pub(super) fn find_next(&mut self, towards: Towards, cx: &mut Context<Self>) {
        if let Some(find) = &mut self.find
            && let Some(current) = find.current
        {
            let count = find.hits.len();
            // After the last comes the first.
            find.current = Some(match towards {
                Towards::End => (current + 1) % count,
                Towards::Start => (current + count - 1) % count,
            });
            self.show_hit(cx);
        }
    }

    fn first_in_sight(&self, cx: &Context<Self>) -> usize {
        let grid = self.grid.as_ref();
        grid.map_or(0, |grid| grid.state.read(cx).visible_range().rows().start)
    }

    fn show_hit(&mut self, cx: &mut Context<Self>) {
        self.mark(cx);
        let hit = self.find.as_ref().and_then(|find| {
            let current = find.current?;
            find.hits.get(current).copied()
        });
        if let (Some(hit), Some(grid)) = (hit, &self.grid) {
            grid.state.update(cx, |state, cx| {
                state.set_selected_cell(hit.row, hit.column + 1, cx);
                let rows = state.visible_range().rows().clone();
                // The last one may be seen only in part.
                if !(rows.start..rows.end.saturating_sub(2)).contains(&hit.row) {
                    // With some rows above it, to see where it is.
                    state.scroll_to_row(hit.row.saturating_sub(3), cx);
                }
                state.scroll_to_col(hit.column + 1, cx);
            });
        }
        cx.notify();
    }

    /// Lets the cells show what was found.
    fn mark(&self, cx: &mut Context<Self>) {
        let hits = self.find.as_ref().map(|find| Arc::clone(&find.hits));
        if let Some(grid) = &self.grid {
            grid.state.update(cx, |state, cx| {
                state.delegate_mut().mark(hits.unwrap_or_default());
                cx.notify();
            });
        }
    }
}

/// From places in the file to places on screen, with the first row first.
fn on_screen(mut found: Vec<Cell>, titles: usize, rows: &[u32]) -> Vec<Cell> {
    let mut places = vec![0; titles + rows.len()];
    for (place, titles) in places.iter_mut().take(titles).zip(0..) {
        *place = titles;
    }
    for (shown, row) in rows.iter().enumerate() {
        if let Some(place) = places.get_mut(*row as usize) {
            *place = titles + shown;
        }
    }
    for cell in &mut found {
        cell.row = places.get(cell.row).copied().unwrap_or(cell.row);
    }
    found.sort_unstable();
    found
}
