//! What all players of the app share: how loud they are, how subtitles look, what happens at
//! the end, and that only one of them is heard.

use gpui_kit::{App, Entity, Global, WeakEntity};
use onyx_player::Volume;
use onyx_player::now_playing::AtEnd;

use crate::PlayerView;

#[derive(Default)]
struct Habits {
    volume: Volume,
    captions: Captions,
    at_end: AtEnd,
    /// The one that plays, or did last.
    playing: Option<WeakEntity<PlayerView>>,
}

/// How the user likes subtitles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Captions {
    pub(crate) is_on: bool,
    /// The name of the one that was chosen last.
    pub(crate) language: Option<String>,
    /// A place in [`Self::SIZES`].
    size: usize,
    /// How strong the letters are, and the ground behind them, in hundredths.
    pub(crate) letters: u8,
    pub(crate) ground: u8,
}

impl Captions {
    /// In hundredths of the usual size.
    const SIZES: [u16; 7] = [50, 75, 100, 125, 150, 200, 300];

    pub(crate) fn scale(&self) -> f32 {
        f32::from(self.size()) / 100.0
    }

    /// In hundredths.
    pub(crate) fn size(&self) -> u16 {
        Self::SIZES.get(self.size).copied().unwrap_or(100)
    }

    pub(crate) fn grow(&mut self) {
        self.size = (self.size + 1).min(Self::SIZES.len() - 1);
    }

    pub(crate) fn shrink(&mut self) {
        self.size = self.size.saturating_sub(1);
    }

    /// Letters that cannot be seen would be of no use.
    pub(crate) fn turn_letters(&mut self) {
        self.letters = if self.letters >= 100 {
            25
        } else {
            self.letters + 25
        };
    }

    pub(crate) fn turn_ground(&mut self) {
        self.ground = if self.ground >= 100 {
            0
        } else {
            self.ground + 25
        };
    }
}

impl Default for Captions {
    fn default() -> Self {
        Self {
            is_on: false,
            language: None,
            size: 2,
            letters: 100,
            ground: 75,
        }
    }
}

impl Global for Habits {}

pub(crate) fn volume(cx: &App) -> Volume {
    cx.try_global::<Habits>()
        .map_or_else(Volume::default, |habits| habits.volume)
}

pub(crate) fn set_volume(volume: Volume, cx: &mut App) {
    cx.default_global::<Habits>().volume = volume;
}

pub(crate) fn captions(cx: &App) -> Captions {
    let habits = cx.try_global::<Habits>();
    habits.map_or_else(Captions::default, |habits| habits.captions.clone())
}

pub(crate) fn set_captions(cx: &mut App, change: impl FnOnce(&mut Captions)) {
    change(&mut cx.default_global::<Habits>().captions);
}

/// The one that plays, or did last.
pub(crate) fn playing(cx: &App) -> Option<Entity<PlayerView>> {
    let habits = cx.try_global::<Habits>()?;
    habits.playing.as_ref()?.upgrade()
}

/// Says that this one plays now. Gives back the one that has to stop for it.
pub(crate) fn take_over(view: &Entity<PlayerView>, cx: &mut App) -> Option<Entity<PlayerView>> {
    let playing = &mut cx.default_global::<Habits>().playing;
    let before = playing.replace(view.downgrade())?.upgrade()?;
    (before != *view).then_some(before)
}

pub(crate) fn at_end(cx: &App) -> AtEnd {
    cx.try_global::<Habits>()
        .map_or_else(AtEnd::default, |habits| habits.at_end)
}

pub(crate) fn set_at_end(at_end: AtEnd, cx: &mut App) {
    cx.default_global::<Habits>().at_end = at_end;
}
