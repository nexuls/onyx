//! Films and music in a reader. On the card one begins at once and has the keys. In the
//! sidebar it waits to be asked, since somebody who walks through a folder wants no noise.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Focusable as _, Subscription, Window};
use onyx_core::AbsPath;
use onyx_player_ui::{PlayerEvent, PlayerView, Start};

use super::coming::Next;
use super::{Around, Reader, ReaderEvent};
use crate::files::FilesEvent;

/// Whoever goes through many files at once does not start a program for each.
const REST: Duration = Duration::from_millis(150);

pub(super) struct Film {
    pub(super) view: Entity<PlayerView>,
    _events: Subscription,
}

impl Reader {
    /// The film on screen.
    pub(crate) fn film(&self) -> Option<&Entity<PlayerView>> {
        self.film.as_ref().map(|film| &film.view)
    }

    /// Whether this film is on screen already. It follows its file by itself.
    pub(super) fn has_film(&self, path: &AbsPath, cx: &App) -> bool {
        self.film().is_some_and(|it| it.read(cx).path() == path)
    }

    pub(super) fn play(&mut self, path: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        match self.around {
            Around::Card => self.open_film(path, window, cx),
            Around::Files => {
                let looking = cx.spawn_in(window, async move |reader, cx| {
                    cx.background_executor().timer(REST).await;
                    // Fails when the folder was closed.
                    let _ = reader.update_in(cx, |reader, window, cx| {
                        reader.open_film(path, window, cx);
                    });
                });
                self.wait_for(Next::Unknown { _looking: looking }, window, cx);
            }
        }
    }

    fn open_film(&mut self, path: AbsPath, window: &mut Window, cx: &mut Context<Self>) {
        let start = match self.around {
            Around::Card => Start::AtOnce,
            Around::Files => Start::WhenAsked,
        };
        let view = cx.new(|cx| PlayerView::new(path, start, cx));
        let seen = cx.observe_in(&view, window, |reader, view, window, cx| {
            if view.read(cx).is_settled() {
                reader.arrive(window, cx);
            }
        });
        // The tabs know the window, which is where a film becomes large.
        let events = cx.subscribe_in(&view, window, |reader, view, event, window, cx| {
            let PlayerEvent::ExtentWanted(extent) = *event;
            let view = view.clone();
            reader.tell_files(window, cx, move |_, _, cx| {
                cx.emit(FilesEvent::StageWanted(view, extent));
            });
        });
        let film = Film {
            view,
            _events: events,
        };
        self.wait_for(Next::Film { film, _seen: seen }, window, cx);
    }

    /// Replaces the film on screen.
    pub(super) fn put_film(
        &mut self,
        next: Option<Film>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = std::mem::replace(&mut self.film, next);
        let had_keys =
            before.is_some_and(|it| it.view.focus_handle(cx).contains_focused(window, cx));
        match (&self.film, self.around) {
            (Some(_), Around::Card) => cx.emit(ReaderEvent::FilmCame),
            (Some(film), Around::Files) if had_keys => {
                film.view.update(cx, |film, cx| film.focus(window, cx));
            }
            (None, _) if had_keys => cx.emit(ReaderEvent::FilmGone),
            (Some(_), Around::Files) | (None, _) => {}
        }
        cx.notify();
    }
}
