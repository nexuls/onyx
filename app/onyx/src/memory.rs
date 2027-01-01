//! [`Memory`]: what the window remembers until the next start.
//!
//! The slices decide what their files hold. Here it is only decided when they
//! are written: shortly after the last change, since dragging the sidebar
//! changes it many times each second, and at the latest when Onyx is closed.

use std::sync::Arc;

use gpui_kit::{App, AppContext as _, Context, Task};
use onyx_apps::Elsewhere;
use onyx_browse::{FolderViews, Habits, ViewSettings};
use onyx_core::AbsPath;
use onyx_git::Known;
use onyx_places::Pins;
use onyx_player::Seen;
use onyx_ui::ActiveSettings as _;
use onyx_workbench::{Geode, Session, SidePart, Sidebar, TabContent, WindowSize, Workspace};

use self::kept::Kept;
use self::shared::{Unshared, Writer};

mod kept;
pub(crate) mod shared;

/// What changes by using Onyx, and the files of all settings.
pub(crate) struct Memory {
    view: Kept<ViewSettings>,
    /// How single folders were left, if the user wants that.
    views: Kept<FolderViews>,
    apps: Kept<Elsewhere>,
    repositories: Kept<Known>,
    sidebar: Kept<Sidebar>,
    pins: Kept<Pins>,
    session: Kept<Session>,
    films: Kept<Seen>,
    /// Read, but not in use yet.
    unshared: Vec<Unshared>,
    /// The files of those in use.
    shared: Vec<Writer>,
}

impl Memory {
    /// Reads what was remembered in the settings folder. Blocks.
    pub(crate) fn read(folder: Option<&AbsPath>) -> Self {
        Self {
            view: Kept::read(folder),
            views: Kept::read(folder),
            apps: Kept::read(folder),
            repositories: Kept::read(folder),
            sidebar: Kept::read(folder),
            pins: Kept::read(folder),
            session: Kept::read(folder),
            films: Kept::read(folder),
            unshared: shared::read(folder),
            shared: Vec::new(),
        }
    }

    /// Lets everything in Onyx use the settings that were read. Has to come before the
    /// window is made.
    pub(crate) fn share(&mut self, cx: &mut App) {
        let unshared = self.unshared.drain(..);
        self.shared.extend(unshared.map(|share| share(cx)));
    }

    /// Leaves the session of the last start as it is, for a window that was opened
    /// to look at one folder. It would take the place of all other tabs.
    pub(crate) fn keep_session(&mut self) {
        self.session.file = None;
        self.session.now.geodes.hide();
    }

    /// Forgets the tabs of the last start, because the user wants to begin elsewhere. The
    /// folders in Geode stay open.
    pub(crate) fn start_anew(&mut self) {
        self.session.now.geodes.hide();
    }

    /// What the last window looked like.
    pub(crate) const fn session(&self) -> &Session {
        &self.session.now
    }

    pub(crate) const fn view(&self) -> ViewSettings {
        self.view.now
    }

    /// How this folder is shown when the user goes there.
    pub(crate) fn view_of(&self, folder: &AbsPath, cx: &App) -> ViewSettings {
        let own = self.own_view(folder, cx);
        own.unwrap_or(self.view.now)
    }

    /// The same, if it was changed for this folder and the user wants that.
    pub(crate) fn own_view(&self, folder: &AbsPath, cx: &App) -> Option<ViewSettings> {
        let remembers = cx.settings::<Habits>().remembers;
        self.views.now.get(folder).filter(|_| remembers)
    }

    /// What other apps open, although Onyx could.
    pub(crate) const fn apps(&self) -> &Elsewhere {
        &self.apps.now
    }

    /// What the user has said about single repositories.
    pub(crate) const fn repositories(&self) -> &Known {
        &self.repositories.now
    }

    pub(crate) const fn sidebar(&self) -> Sidebar {
        self.sidebar.now
    }

    pub(crate) const fn pins(&self) -> &Pins {
        &self.pins.now
    }

    /// Where films were left.
    pub(crate) const fn films(&self) -> &Seen {
        &self.films.now
    }

    pub(crate) fn remember_films(&mut self, seen: Seen, cx: &App) {
        self.films.change(seen, cx);
    }

    pub(crate) fn remember_view(&mut self, settings: ViewSettings, cx: &mut Context<Self>) {
        self.view.change(settings, cx);
        cx.notify();
    }

    /// Notes how one folder is shown.
    pub(crate) fn remember_view_of(&mut self, folder: AbsPath, view: ViewSettings, cx: &App) {
        let mut views = self.views.now.clone();
        views.set(folder, view);
        self.views.change(views, cx);
    }

    /// Forgets how single folders are shown.
    pub(crate) fn forget_views(&mut self, cx: &mut Context<Self>) {
        self.views.change(FolderViews::default(), cx);
        cx.notify();
    }

    /// Whether some folder is shown in its own way.
    pub(crate) fn has_views(&self) -> bool {
        !self.views.now.is_empty()
    }

    pub(crate) fn remember_apps(&mut self, elsewhere: Elsewhere, cx: &mut Context<Self>) {
        self.apps.change(elsewhere, cx);
        cx.notify();
    }

    pub(crate) fn remember_repositories(&mut self, known: Known, cx: &App) {
        self.repositories.change(known, cx);
    }

    pub(crate) fn remember_sidebar(&mut self, sidebar: Sidebar, cx: &mut Context<Self>) {
        self.sidebar.change(sidebar, cx);
        cx.notify();
    }

    pub(crate) fn remember_pins(&mut self, pins: Pins, cx: &mut Context<Self>) {
        self.pins.change(pins, cx);
        cx.notify();
    }

    /// Notes the open tabs. Nobody draws them from here, so nobody is told.
    pub(crate) fn remember_tabs(&mut self, tabs: Workspace<TabContent>, cx: &App) {
        self.change_session(cx, |session| session.tabs = Some(tabs));
    }

    pub(crate) fn remember_window(&mut self, window: WindowSize, cx: &App) {
        self.change_session(cx, |session| session.window = Some(window));
    }

    /// Notes that a folder is on screen in Geode, and tells how it was left.
    pub(crate) fn enter_geode(&mut self, folder: &AbsPath, cx: &App) -> Geode {
        self.change_session(cx, |session| session.geodes.enter(folder).clone())
    }

    /// Notes that the explorer is on screen again.
    pub(crate) fn hide_geodes(&mut self, cx: &App) {
        self.change_session(cx, |session| session.geodes.hide());
    }

    pub(crate) fn close_geode(&mut self, folder: &AbsPath, cx: &App) {
        self.change_session(cx, |session| session.geodes.close(folder));
    }

    /// Lets go of a closed folder in Geode.
    pub(crate) fn forget_geode(&mut self, folder: &AbsPath, cx: &App) {
        self.change_session(cx, |session| session.geodes.forget(folder));
    }

    pub(crate) fn forget_closed_geodes(&mut self, cx: &App) {
        self.change_session(cx, |session| session.geodes.forget_left());
    }

    /// The same for the tabs in Geode, if it is still open.
    pub(crate) fn remember_geode_tabs(
        &mut self,
        folder: &AbsPath,
        tabs: Workspace<TabContent>,
        cx: &App,
    ) {
        self.change_session(cx, |session| {
            if let Some(geode) = session.geodes.open_mut(folder) {
                geode.tabs = tabs;
            }
        });
    }

    pub(crate) fn remember_folds(&mut self, folder: &AbsPath, unfolded: Vec<AbsPath>, cx: &App) {
        self.change_session(cx, |session| {
            if let Some(geode) = session.geodes.open_mut(folder) {
                geode.unfolded = unfolded;
            }
        });
    }

    /// Notes which part of the sidebar of a folder in Geode is in front.
    pub(crate) fn remember_side(&mut self, folder: &AbsPath, side: SidePart, cx: &App) {
        self.change_session(cx, |session| {
            if let Some(geode) = session.geodes.open_mut(folder) {
                geode.side = side;
            }
        });
    }

    fn change_session<T>(&mut self, cx: &App, change: impl FnOnce(&mut Session) -> T) -> T {
        let mut session = self.session.now.clone();
        let told = change(&mut session);
        self.session.change(session, cx);
        told
    }

    /// Writes at once what still waits, because Onyx is about to end.
    pub(crate) fn write_now(&self, cx: &App) -> Task<()> {
        let mut writers: Vec<Writer> = vec![
            Arc::new(self.view.writer()),
            Arc::new(self.views.writer()),
            Arc::new(self.apps.writer()),
            Arc::new(self.repositories.writer()),
            Arc::new(self.sidebar.writer()),
            Arc::new(self.pins.writer()),
            Arc::new(self.session.writer()),
            Arc::new(self.films.writer()),
        ];
        writers.extend(self.shared.iter().cloned());
        cx.background_spawn(async move {
            for write in writers {
                write();
            }
        })
    }
}

#[cfg(test)]
mod tests;
