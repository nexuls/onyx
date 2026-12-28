//! Films that go on outside of their tab. Each of them has one all the same, which is where
//! it comes back to, and closing that ends it (PLY-06).

use gpui_kit::{App, AppContext as _, Context, Entity, EntityId, Window};
use onyx_core::AbsPath;
use onyx_player::Habits;
use onyx_player_ui::{Extent, PlayerEvent, PlayerView};

use onyx_ui::ActiveSettings as _;

use super::{Files, FilesEvent};
use crate::own_app::View;
use crate::reader::Reader;
use crate::tab::TabView;

impl Files {
    /// The tab that this film belongs to.
    pub(crate) fn tab_of(&self, film: &Entity<PlayerView>, cx: &App) -> Option<Entity<TabView>> {
        let mut tabs = self.tabs(cx).into_iter();
        tabs.find(|tab| tab.read(cx).player() == Some(film))
    }

    pub(super) fn on_player_event(
        &mut self,
        film: &Entity<PlayerView>,
        event: PlayerEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            // The tab says something else now, and is remembered with it.
            PlayerEvent::FileChanged => self.workspace.update(cx, |_, cx| cx.notify()),
            PlayerEvent::ExtentWanted(_)
            | PlayerEvent::KeysLeft
            | PlayerEvent::StepWanted(_)
            | PlayerEvent::LookWanted => {
                cx.emit(FilesEvent::FilmWants(film.clone(), event));
            }
        }
    }

    /// The tab in front was this one before. A film in it may go on in the corner, and one in
    /// the new tab comes back from there.
    pub(super) fn note_film(&self, before: Option<EntityId>, cx: &mut Context<Self>) {
        if !cx.settings::<Habits>().shrinks {
            return;
        }
        Self::fetch_film(&self.current(cx).clone(), cx);
        let mut tabs = self.tabs(cx).into_iter();
        let left = tabs.find(|tab| Some(tab.entity_id()) == before);
        // Another pane may have the keys now, and the film is still there.
        let left = left.filter(|left| {
            let mut panes = self.workspace.read(cx).workspace().panes();
            panes.all(|pane| pane.tabs.current() != left)
        });
        let film = left.and_then(|tab| tab.read(cx).player().cloned());
        let film = film.filter(|film| {
            let film = film.read(cx);
            film.is_playing() && !film.is_song() && film.extent() == Extent::Inside
        });
        if let Some(film) = film {
            cx.emit(FilesEvent::FilmLeft(film));
        }
    }

    /// Lets the tab of a film stay, so that nothing takes its place. A film from a sidebar
    /// gets one. False if the film is none of these.
    pub(crate) fn house_film(
        &mut self,
        film: &Entity<PlayerView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(tab) = self.tab_of(film, cx) {
            Self::keep(&tab, cx);
            self.workspace.update(cx, |_, cx| cx.notify());
            return true;
        }
        let taken = self.take_film(window, cx, |other, _| other == film);
        if let Some(film) = taken {
            self.receive_film(film, window, cx);
            return true;
        }
        false
    }

    /// Takes a film into a tab behind the one in front.
    pub(crate) fn receive_film(
        &mut self,
        film: Entity<PlayerView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.tab_in(View::Film, film.read(cx).path(), cx);
        let tab = cx.new(|_| TabView::Player {
            view: film,
            kept: true,
        });
        self.listen(&tab, window, cx);
        self.change(window, cx, |workspace| {
            workspace.focused_mut().tabs.open_behind(tab);
        });
        // One of the same file would be a second home.
        if let Some(before) = before {
            self.close_anyway(&before, window, cx);
        }
    }

    /// Closes the tab of a film, but never the window with it.
    pub(crate) fn close_film(
        &mut self,
        film: &Entity<PlayerView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.tab_of(film, cx) {
            if self.tabs(cx).len() == 1 {
                self.begin_again(window, cx);
            }
            self.close_anyway(&tab, window, cx);
        }
    }

    /// Whoever opens a film that plays in the corner wants to see it large again.
    pub(super) fn fetch_film(tab: &Entity<TabView>, cx: &mut Context<Self>) {
        let film = tab.read(cx).player().cloned();
        if let Some(film) = film.filter(|film| film.read(cx).extent() == Extent::Small) {
            film.update(cx, |film, cx| film.want(Extent::Inside, cx));
        }
    }

    /// The film of this file, if a sidebar has it.
    pub(super) fn take_film_of(
        &self,
        file: &AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<PlayerView>> {
        self.take_film(window, cx, |film, cx| film.read(cx).path() == file)
    }

    fn take_film(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        is_it: impl Fn(&Entity<PlayerView>, &App) -> bool,
    ) -> Option<Entity<PlayerView>> {
        let has_it = |reader: &Entity<Reader>| {
            let film = reader.read(cx).film();
            film.is_some_and(|film| is_it(film, cx))
        };
        let reader = self.readers(cx).into_iter().find(has_it)?;
        reader.update(cx, |reader, cx| reader.take_film(window, cx))
    }
}
