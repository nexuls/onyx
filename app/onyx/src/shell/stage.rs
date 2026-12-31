//! The stage: a film that fills the window or the screen, above everything else (PLY-06).
//!
//! It is the same view as in its tab, card, sidebar or corner, which stays empty meanwhile. So the
//! film goes on without a break, and comes back to where it was.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, Entity, Window, black, div};
use onyx_player_ui::{Extent, PlayerView};

use super::Shell;

pub(super) struct Stage {
    film: Entity<PlayerView>,
    screen: Screen,
}

/// The window manager needs a moment to give all of the screen, and may also take it back.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// Only the window is needed.
    NotAsked,
    Asked,
    Given,
}

impl Shell {
    /// Gives a film so much room.
    pub(super) fn give_room(
        &mut self,
        film: &Entity<PlayerView>,
        extent: Extent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if extent == Extent::Inside && self.stage.is_none() {
            self.bring_back(film, window, cx);
            return;
        }
        if self.stage.as_ref().is_some_and(|stage| stage.film != *film) {
            self.leave_stage(window, cx);
        }
        let before = self.stage.as_ref().map(|stage| stage.screen);
        let is_full = matches!(before, Some(Screen::Asked | Screen::Given));
        let screen = match extent {
            Extent::Inside => {
                self.leave_stage(window, cx);
                return;
            }
            Extent::Small => {
                self.make_small(film, window, cx);
                return;
            }
            Extent::Theatre => {
                if is_full {
                    window.toggle_fullscreen();
                }
                Screen::NotAsked
            }
            Extent::Full => match before {
                Some(before @ (Screen::Asked | Screen::Given)) => before,
                Some(Screen::NotAsked) | None if window.is_fullscreen() => Screen::NotAsked,
                Some(Screen::NotAsked) | None => {
                    window.toggle_fullscreen();
                    Screen::Asked
                }
            },
        };
        self.stage = Some(Stage {
            film: film.clone(),
            screen,
        });
        film.update(cx, |film, cx| {
            film.set_extent(extent, cx);
            film.focus(window, cx);
        });
        cx.notify();
    }

    /// Brings a film before the user, who may have been in another program.
    pub(super) fn show_film(
        &mut self,
        film: &Entity<PlayerView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.activate_window();
        // Large, or in the corner, it can be seen already.
        if film.read(cx).extent() != Extent::Inside {
            return;
        }
        let mut all = self.all_files().into_iter();
        if let Some(tab) = all.find_map(|files| files.read(cx).tab_of(film, cx)) {
            self.show_tab(&tab, window, cx);
        }
    }

    /// The film goes back to where it came from.
    pub(super) fn leave_stage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stage) = self.stage.take() else {
            return;
        };
        match stage.screen {
            Screen::Asked | Screen::Given => window.toggle_fullscreen(),
            Screen::NotAsked => {}
        }
        // It keeps the keys, unless somebody takes them.
        let before = if self.small.is(&stage.film) {
            Extent::Small
        } else {
            Extent::Inside
        };
        stage
            .film
            .update(cx, |film, cx| film.set_extent(before, cx));
        cx.notify();
    }

    /// The window has moved, or has another size.
    pub(super) fn note_bounds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.note_full_screen(window, cx) {
            let size = crate::start::size_of(window);
            let memory = &self.memory;
            memory.update(cx, |memory, cx| memory.remember_window(size, cx));
        }
    }

    /// The window has changed. True if its size belongs to a film, and is not to be
    /// remembered.
    pub(super) fn note_full_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let is_full = window.is_fullscreen();
        let Some(stage) = &mut self.stage else {
            return is_full;
        };
        match (stage.screen, is_full) {
            (Screen::Asked, true) => stage.screen = Screen::Given,
            (Screen::Given, false) => {
                // The user has left it with the keys of the desktop.
                stage.screen = Screen::NotAsked;
                self.leave_stage(window, cx);
            }
            (Screen::Asked, false) | (Screen::Given, true) | (Screen::NotAsked, _) => {}
        }
        is_full
            || self
                .stage
                .as_ref()
                .is_some_and(|it| it.screen == Screen::Asked)
    }

    /// Gives the keys to the film, if there is one.
    pub(super) fn focus_stage(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(stage) = &self.stage {
            stage.film.update(cx, |film, cx| film.focus(window, cx));
        }
        self.stage.is_some()
    }

    pub(super) const fn has_stage(&self) -> bool {
        self.stage.is_some()
    }

    pub(super) fn stage(&self) -> Option<Div> {
        let film = self.stage.as_ref()?.film.clone();
        let all = div().absolute().inset_0().bg(black()).occlude();
        Some(all.child(film))
    }
}
