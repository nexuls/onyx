//! [`BrowseView`]: shows one folder at a time and walks between folders.

use std::time::Duration;

use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, MouseDownEvent,
    Pixels, ScrollStrategy, SharedString, Subscription, Task, UniformListScrollHandle, Window, px,
};
use onyx_browse::{
    Feed, Filter, FolderError, History, Listing, Options, Selection, Snapshot, TileSize,
    ViewSettings, Visit,
};
use onyx_core::{AbsPath, EntryName};

pub(crate) use self::arrangement::{Arrangement, icon_side};
use self::band::Band;
use self::filter::FilterField;
use crate::path_bar::{PathBar, PathBarEvent};
use crate::typing::Typing;
use crate::{BrowseEvent, words};

mod arrangement;
mod band;
mod commands;
mod filter;
mod render;
mod scrolling;
#[cfg(test)]
mod tests;

/// Quicker folders never show that they are loading, which would only flicker.
const PATIENCE: Duration = Duration::from_millis(150);

/// One folder on screen, with its path bar and history.
pub struct BrowseView {
    history: History,
    options: Options,
    /// Kept between folders, unlike the filter.
    feed: Feed,
    screen: Screen,
    pub(crate) selection: Selection,
    /// The row to put at the top when it appears, after going back.
    awaited_top: Option<EntryName>,
    status: SharedString,
    typing: Typing,
    /// Where the mouse was pressed last.
    pressed: MouseDownEvent,
    /// The box drawn with the mouse, while it is.
    band: Option<Band>,
    pub(crate) arrangement: Arrangement,
    /// Kept while the list is shown, for the way back.
    tile_size: TileSize,
    /// The width of the list at the last layout.
    width: Pixels,
    pub(crate) scroll: UniformListScrollHandle,
    pub(crate) focus: FocusHandle,
    path_bar: Entity<PathBar>,
    filter: Option<FilterField>,
    /// Brings the snapshots of the current feed. Replacing it drops the old
    /// one, so a slow folder can never show up in place of a later one.
    #[allow(dead_code, reason = "kept because dropping it ends the task")]
    updates: Task<()>,
    _path_bar_events: Subscription,
}

/// What there is to draw.
enum Screen {
    /// Nothing has arrived. `long` once the user should be told.
    Opening { long: bool },
    /// The latest state of the folder.
    Showing(Snapshot),
}

impl EventEmitter<BrowseEvent> for BrowseView {}

impl Focusable for BrowseView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BrowseView {
    /// Opens a folder and shows it as `settings` say. `home` is where `~` leads.
    pub fn new(
        folder: AbsPath,
        home: Option<AbsPath>,
        settings: ViewSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let path_bar = cx.new(|_| PathBar::new(folder.clone(), home));
        let events = cx.subscribe_in(&path_bar, window, |view, _, event, window, cx| {
            match event {
                PathBarEvent::Chosen(folder) => view.go_to(folder.clone(), cx),
                PathBarEvent::Closed => {}
            }
            window.focus(&view.focus, cx);
        });
        let options = Options {
            order: settings.order,
            show_hidden: settings.show_hidden,
            filter: Filter::default(),
        };
        let (feed, updates) = Self::open(folder.clone(), options.clone(), cx);
        Self {
            history: History::new(folder),
            options,
            feed,
            screen: Screen::Opening { long: false },
            selection: Selection::default(),
            awaited_top: None,
            status: SharedString::default(),
            typing: Typing::default(),
            pressed: MouseDownEvent::default(),
            band: None,
            arrangement: Arrangement::new(settings),
            tile_size: settings.tile_size,
            // Until the first layout, as in a usual window.
            width: px(800.0),
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle().tab_stop(true),
            path_bar,
            filter: None,
            updates,
            _path_bar_events: events,
        }
    }

    /// The folder on screen.
    #[must_use]
    pub fn folder(&self) -> &AbsPath {
        &self.history.now().folder
    }

    /// One line about the selection or the folder.
    #[must_use]
    pub fn status(&self) -> SharedString {
        self.status.clone()
    }

    /// Whether the folder is fully listed, or known to be unreadable.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        match &self.screen {
            Screen::Opening { .. } => false,
            Screen::Showing(snapshot) => !matches!(snapshot.listing, Listing::Loading(_)),
        }
    }

    /// Shows another folder. The current one stays in the history.
    pub fn go_to(&mut self, folder: AbsPath, cx: &mut Context<Self>) {
        self.visit(Visit::new(folder), cx);
    }

    /// Lists the folder again. Only needed where changes are not noticed, as on
    /// some network drives.
    pub fn refresh(&mut self) {
        self.feed.refresh();
    }

    /// Asks for a new list only if changes would be missed otherwise.
    pub fn refresh_if_not_live(&mut self) {
        if let Screen::Showing(snapshot) = &self.screen
            && !snapshot.live
        {
            self.refresh();
        }
    }

    fn visit(&mut self, visit: Visit, cx: &mut Context<Self>) {
        if visit.folder == *self.folder() && visit.cursor.is_none() {
            return self.refresh();
        }
        self.remember_place(cx);
        self.history.go(visit);
        self.show_visit(cx);
    }

    /// Notes where the user is, so that coming back leads there.
    fn remember_place(&mut self, cx: &App) {
        let cursor = self.selection.cursor().map(|row| row.name.clone());
        let top = self.top_row(cx).map(|(name, _)| name);
        self.history.remember(cursor, top);
    }

    /// Opens what the history points at.
    fn show_visit(&mut self, cx: &mut Context<Self>) {
        let visit = self.history.now().clone();
        self.options.filter = Filter::default();
        self.filter = None;
        (self.feed, self.updates) = Self::open(visit.folder.clone(), self.options.clone(), cx);
        self.screen = Screen::Opening { long: false };
        self.selection = Selection::starting_at(visit.cursor);
        self.awaited_top = visit.top;
        self.band = None;
        self.status = SharedString::default();
        self.scroll = UniformListScrollHandle::new();
        let folder = visit.folder;
        self.path_bar.update(cx, |bar, cx| bar.show(folder, cx));
        cx.emit(BrowseEvent::FolderChanged);
        cx.notify();
    }

    fn open(folder: AbsPath, options: Options, cx: &Context<Self>) -> (Feed, Task<()>) {
        // Room for one: a snapshot that was not drawn yet is replaced by the
        // next, so a busy folder cannot pile up work here.
        let (sender, snapshots) = async_channel::bounded(1);
        let feed = Feed::open(folder, options, move |snapshot| {
            // Fails when the view has moved on.
            let _ = sender.force_send(snapshot);
        });
        let updates = cx.spawn(async move |view, cx| {
            let patience = cx.background_executor().timer(PATIENCE);
            let waiting = cx.spawn({
                let view = view.clone();
                async move |cx| {
                    patience.await;
                    let _ = view.update(cx, |view, cx| {
                        view.screen = Screen::Opening { long: true };
                        cx.notify();
                    });
                }
            });
            let mut waiting = Some(waiting);
            while let Ok(snapshot) = snapshots.recv().await {
                waiting.take();
                if view
                    .update(cx, |view, cx| view.receive(snapshot, cx))
                    .is_err()
                {
                    return;
                }
            }
        });
        (feed, updates)
    }

    fn receive(&mut self, snapshot: Snapshot, cx: &mut Context<Self>) {
        // Someone typed the path of a file: show it where it lies.
        if let Listing::Failed(FolderError::NotAFolder) = snapshot.listing
            && matches!(self.screen, Screen::Opening { .. })
            && let (Some(parent), cursor) = (self.folder().parent(), self.folder().name())
        {
            self.history.replace(Visit {
                cursor,
                ..Visit::new(parent)
            });
            return self.show_visit(cx);
        }

        let top = self.top_row(cx);
        if let Some(rows) = snapshot.listing.rows() {
            let appeared = self.selection.follow(rows);
            if let Some(band) = &mut self.band {
                band.follow(rows);
            }
            let anchor = self.awaited_top.as_ref();
            if let Some(position) = anchor.and_then(|name| rows.position(name)) {
                self.awaited_top = None;
                self.scroll_to(position, px(0.0), cx);
            } else if let Some(position) = appeared {
                self.reveal(position, ScrollStrategy::Center);
            } else if let Some((name, offset)) = top
                && self.rows().is_some_and(|old| old.order() == rows.order())
                && let Some(position) = rows.position(&name)
            {
                // Files that come and go above must not move what is on screen.
                self.scroll_to(position, offset, cx);
            }
        }
        self.screen = Screen::Showing(snapshot);
        self.update_status();
        cx.notify();
    }

    fn update_status(&mut self) {
        let status = self.rows().map(|rows| words::status(rows, &self.selection));
        let live = !matches!(&self.screen, Screen::Showing(snapshot) if !snapshot.live);
        self.status = match status {
            // Better to say so than to show old files as if they were current.
            Some(status) if !live => {
                format!("{status} (changes do not appear here by themselves, F5 updates)").into()
            }
            status => status.unwrap_or_default().into(),
        };
    }

    pub(crate) fn rows(&self) -> Option<&onyx_browse::Rows> {
        match &self.screen {
            Screen::Showing(snapshot) => snapshot.listing.rows(),
            Screen::Opening { .. } => None,
        }
    }
}
