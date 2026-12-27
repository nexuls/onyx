//! What all players of the app share: how loud they are, and that only one of them is heard.

use gpui_kit::{App, Entity, Global, WeakEntity};
use onyx_player::Volume;

use crate::PlayerView;

#[derive(Default)]
struct Habits {
    volume: Volume,
    /// The one that plays, or did last.
    playing: Option<WeakEntity<PlayerView>>,
}

impl Global for Habits {}

pub(crate) fn volume(cx: &App) -> Volume {
    cx.try_global::<Habits>()
        .map_or_else(Volume::default, |habits| habits.volume)
}

pub(crate) fn set_volume(volume: Volume, cx: &mut App) {
    cx.default_global::<Habits>().volume = volume;
}

/// Says that this one plays now. Gives back the one that has to stop for it.
pub(crate) fn take_over(view: &Entity<PlayerView>, cx: &mut App) -> Option<Entity<PlayerView>> {
    let playing = &mut cx.default_global::<Habits>().playing;
    let before = playing.replace(view.downgrade())?.upgrade()?;
    (before != *view).then_some(before)
}
