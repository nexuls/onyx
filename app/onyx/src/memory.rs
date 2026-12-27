//! [`Memory`]: what the window remembers until the next start.
//!
//! The slices decide what their files hold. Here it is only decided when they
//! are written: shortly after the last change, since dragging the sidebar
//! changes it many times each second, and at the latest when Onyx is closed.

use gpui_kit::{App, AppContext as _, Context, Task};
use onyx_apps::Elsewhere;
use onyx_browse::ViewSettings;
use onyx_core::AbsPath;
use onyx_git::{Known, Looks};
use onyx_places::Pins;
use onyx_player::Seen;
use onyx_workbench::{Geode, Session, SidePart, Sidebar, TabContent, WindowSize, Workspace};

use kept::Kept;

mod kept;

/// The settings that change by using Onyx, without a dialog.
pub(crate) struct Memory {
    view: Kept<ViewSettings>,
    preview: Kept<onyx_preview::Settings>,
    apps: Kept<Elsewhere>,
    git: Kept<Looks>,
    repositories: Kept<Known>,
    sidebar: Kept<Sidebar>,
    pins: Kept<Pins>,
    session: Kept<Session>,
    films: Kept<Seen>,
}

impl Memory {
    /// Reads what was remembered in the settings folder. Blocks.
    pub(crate) fn read(folder: Option<&AbsPath>) -> Self {
        Self {
            view: Kept::read(folder),
            preview: Kept::read(folder),
            apps: Kept::read(folder),
            git: Kept::read(folder),
            repositories: Kept::read(folder),
            sidebar: Kept::read(folder),
            pins: Kept::read(folder),
            session: Kept::read(folder),
            films: Kept::read(folder),
        }
    }

    /// Leaves the session of the last start as it is, for a window that was opened
    /// to look at one folder. It would take the place of all other tabs.
    pub(crate) fn keep_session(&mut self) {
        self.session.file = None;
        self.session.now.geodes.hide();
    }

    /// What the last window looked like.
    pub(crate) const fn session(&self) -> &Session {
        &self.session.now
    }

    pub(crate) const fn view(&self) -> ViewSettings {
        self.view.now
    }

    /// Which files get a small picture, and the preview beside them.
    pub(crate) const fn preview(&self) -> onyx_preview::Settings {
        self.preview.now
    }

    /// What other apps open, although Onyx could.
    pub(crate) const fn apps(&self) -> &Elsewhere {
        &self.apps.now
    }

    /// How git is shown.
    pub(crate) const fn git(&self) -> Looks {
        self.git.now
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

    pub(crate) fn remember_preview(
        &mut self,
        settings: onyx_preview::Settings,
        cx: &mut Context<Self>,
    ) {
        self.preview.change(settings, cx);
        cx.notify();
    }

    pub(crate) fn remember_apps(&mut self, elsewhere: Elsewhere, cx: &App) {
        self.apps.change(elsewhere, cx);
    }

    /// The views have told each other already.
    pub(crate) fn remember_git(&mut self, looks: Looks, cx: &App) {
        self.git.change(looks, cx);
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
        let (view, sidebar) = (self.view.writer(), self.sidebar.writer());
        let (preview, apps) = (self.preview.writer(), self.apps.writer());
        let (git, repositories) = (self.git.writer(), self.repositories.writer());
        let (pins, session) = (self.pins.writer(), self.session.writer());
        let films = self.films.writer();
        cx.background_spawn(async move {
            view();
            preview();
            apps();
            git();
            repositories();
            sidebar();
            pins();
            session();
            films();
        })
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use onyx_browse::Layout;
    use onyx_testkit::Tree;

    use super::kept::REST;
    use super::*;

    #[gpui_kit::test]
    fn changes_are_written_once_things_rest(cx: &mut TestAppContext) {
        let tree = Tree::new(&[]);
        let folder = tree.path();
        let memory = cx.new(|_| Memory::read(Some(&folder)));
        let mut sidebar = Sidebar::default();
        for width in [300.0, 310.0, 320.0] {
            sidebar.drag_to(width);
            memory.update(cx, |memory, cx| memory.remember_sidebar(sidebar, cx));
        }
        cx.run_until_parked();
        let read = || Memory::read(Some(&folder)).sidebar();
        assert_eq!(read(), Sidebar::default());
        cx.executor().advance_clock(REST);
        cx.run_until_parked();
        assert_eq!(read(), sidebar);
    }

    #[gpui_kit::test]
    async fn closing_does_not_lose_the_last_change(cx: &mut TestAppContext) {
        let tree = Tree::new(&[]);
        let folder = tree.path();
        let memory = cx.new(|_| Memory::read(Some(&folder)));
        let view = ViewSettings {
            layout: Layout::Grid,
            ..ViewSettings::default()
        };
        memory
            .update(cx, |memory, cx| {
                memory.remember_view(view, cx);
                memory.write_now(cx)
            })
            .await;
        assert_eq!(Memory::read(Some(&folder)).view(), view);
    }
}
