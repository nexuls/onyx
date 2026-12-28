//! Remembers where a film was left (PLY-08). The app keeps that until the next start.

use std::time::Duration;

use gpui_kit::{App, Global};
use onyx_core::AbsPath;
use onyx_player::Seen;

use super::PlayerView;
use crate::habits;

/// So much of a film may be seen before it is noted again.
const OFTEN: Duration = Duration::from_secs(5);

/// How far films were seen. The app sets it at the start, and observes it.
#[derive(Default)]
pub struct SeenFilms(pub Seen);

impl Global for SeenFilms {}

impl SeenFilms {
    /// Goes along with files and folders that were moved or renamed.
    pub fn follow(moves: &[(AbsPath, AbsPath)], cx: &mut App) {
        cx.default_global::<Self>().0.follow(moves);
    }

    /// All of them, with the film that plays at this moment.
    pub fn now(cx: &mut App) -> Seen {
        if let Some(playing) = habits::playing(cx) {
            playing.update(cx, |view, cx| view.note_after(Duration::ZERO, cx));
        }
        cx.default_global::<Self>().0.clone()
    }
}

impl PlayerView {
    /// Where this film goes on.
    pub(super) fn left_at(&self, whole: Option<Duration>, cx: &App) -> Duration {
        if !habits::now(cx).goes_on {
            return Duration::ZERO;
        }
        let seen = cx.try_global::<SeenFilms>();
        seen.map_or(Duration::ZERO, |seen| seen.0.at(&self.path, whole))
    }

    /// Notes the place now and then while it plays, and each time it stands still.
    pub(super) fn note_place(&mut self, cx: &mut App) {
        let often = if self.is_playing() {
            OFTEN
        } else {
            Duration::ZERO
        };
        self.note_after(often, cx);
    }

    /// Notes it if the film has gone on by more than this. One that nobody has touched says
    /// nothing, since the same film may have gone on elsewhere.
    pub(super) fn note_after(&mut self, much: Duration, cx: &mut App) {
        let Some(player) = self.player() else {
            return;
        };
        let (place, whole) = (player.place(), player.film().duration);
        if place.abs_diff(self.noted) > much {
            self.noted = place;
            let path = self.path.clone();
            cx.default_global::<SeenFilms>().0.note(&path, place, whole);
        }
    }
}
