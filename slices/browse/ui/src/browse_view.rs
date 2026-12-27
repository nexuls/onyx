//! [`BrowseView`]: shows one folder at a time and walks between folders.

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Instant;

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    MouseDownEvent, Pixels, SharedString, Subscription, Task, UniformListScrollHandle, Window, px,
};
use onyx_browse::{
    ColumnWidths, Feed, Filter, History, Listing, Options, Selection, Snapshot, TileSize,
    ViewSettings, Visit,
};
use onyx_core::{AbsPath, EntryName, Marks};

pub(crate) use self::arrangement::{Arrangement, icon_side};
use self::band::Band;
use self::beside::Beside;
use self::dropping::Aim;
use self::filter::FilterField;
use self::menu::FillMenu;
use self::naming::Naming;
use crate::path_bar::{PathBar, PathBarEvent};
use crate::pictures::{Awaited, Pictures};
use crate::toolbar::Tool;
use crate::typing::Typing;
use crate::{BrowseEvent, words};

mod arrangement;
mod band;
mod beside;
mod commands;
mod dropping;
mod edge;
mod filter;
mod looking;
mod menu;
mod naming;
mod render;
mod scrolling;
#[cfg(test)]
mod tests;
mod updates;
mod versions;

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
    /// Files were carried away from there, so letting go is no click.
    strayed: bool,
    /// The box drawn with the mouse, while it is.
    band: Option<Band>,
    /// Files above the list, while there are.
    aim: Option<Aim>,
    /// The last step of scrolling, while something is held at an end.
    scrolled: Option<Instant>,
    pub(crate) arrangement: Arrangement,
    /// Kept while the list is shown, for the way back.
    tile_size: TileSize,
    /// The widths of the columns beside the name.
    column_widths: ColumnWidths,
    /// The width of the list at the last layout.
    width: Pixels,
    /// The same with what is beside the list.
    whole_width: Pixels,
    beside: Option<Beside>,
    pub(crate) scroll: UniformListScrollHandle,
    pub(crate) focus: FocusHandle,
    path_bar: Entity<PathBar>,
    filter: Option<FilterField>,
    naming: Option<Naming>,
    /// A new entry that the user should name as soon as it appears.
    naming_next: Option<EntryName>,
    menu: Option<FillMenu>,
    /// A button of the app beside those of this slice.
    pub(crate) tools: Vec<Tool>,
    /// Files that wait to be moved, here or in other folders.
    cut: Rc<HashSet<AbsPath>>,
    /// What version control says about the files, if it knows them.
    marks: Option<Marks>,
    /// Where small pictures of the files come from.
    pub(crate) pictures: Option<Pictures>,
    pub(crate) awaited: Awaited,
    window: AnyWindowHandle,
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
                PathBarEvent::FilesDropped { files, into } => {
                    let (files, into) = (files.clone(), into.clone());
                    // The files stay in focus, and so do the keys.
                    return cx.emit(BrowseEvent::FilesDropped { files, into });
                }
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
            strayed: false,
            band: None,
            aim: None,
            scrolled: None,
            arrangement: Arrangement::new(settings),
            tile_size: settings.tile_size,
            column_widths: settings.columns,
            // Until the first layout, as in a usual window.
            width: px(800.0),
            whole_width: px(0.0),
            beside: None,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle().tab_stop(true),
            path_bar,
            filter: None,
            naming: None,
            naming_next: None,
            menu: None,
            tools: Vec::new(),
            cut: Rc::default(),
            marks: None,
            pictures: None,
            awaited: Awaited::default(),
            window: window.window_handle(),
            updates,
            _path_bar_events: events,
        }
    }

    /// Puts buttons of the app beside the path. This slice does not know what they
    /// are for.
    pub fn set_tools(&mut self, tools: Vec<Tool>) {
        self.tools = tools;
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
        self.naming = None;
        self.naming_next = None;
        (self.feed, self.updates) = Self::open(visit.folder.clone(), self.options.clone(), cx);
        self.screen = Screen::Opening { long: false };
        self.selection = Selection::starting_at(visit.cursor);
        self.awaited_top = visit.top;
        self.band = None;
        self.awaited.clear();
        self.status = SharedString::default();
        self.scroll = UniformListScrollHandle::new();
        let folder = visit.folder;
        self.path_bar.update(cx, |bar, cx| bar.show(folder, cx));
        cx.emit(BrowseEvent::FolderChanged);
        cx.notify();
    }

    /// Draws these files fainter, because they were cut.
    pub fn set_cut(&mut self, cut: Rc<HashSet<AbsPath>>, cx: &mut Context<Self>) {
        self.cut = cut;
        cx.notify();
    }

    pub(crate) fn is_cut(&self, name: &EntryName) -> bool {
        !self.cut.is_empty() && self.cut.contains(&self.folder().join(name))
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
