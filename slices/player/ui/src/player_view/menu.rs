//! The menu with the speeds, what happens at the end, the sounds of films that have several,
//! the subtitles, and what the film costs.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, Context};
use onyx_player::now_playing::AtEnd;
use onyx_player::{Loudness, SoundTrack, Speed};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::{MenuCommands as _, menu_row};

use super::controls::light;
use super::sign::speed_words;
use super::{Extent, PlayerView};
use crate::actions::{
    ChooseSpeed, ChooseSubtitles, ChooseTrack, ToggleEven, ToggleNext, ToggleRepeat, ToggleStats,
};
use crate::habits;
use crate::languages::track_name;

impl PlayerView {
    pub(super) fn menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let player = self.player();
        let now = player.map_or(Speed::NORMAL, |player| player.look().speed);
        let track = player.map_or(0, onyx_player::Player::track);
        let sounds = player.map(|player| player.film().sounds.iter().map(name).collect());
        let sounds: Vec<String> = sounds.unwrap_or_default();
        let choices = self.choices();
        let shown = self.words.chosen.as_ref();
        let shown = shown.and_then(|it| choices.iter().position(|choice| choice.source == *it));
        let words: Vec<_> = choices.into_iter().map(|choice| choice.name).collect();
        let (loudness, has_sound) = (habits::loudness(cx), !sounds.is_empty());
        let (at_end, walks) = (habits::at_end(cx), self.walks());
        let (is_small, has_stats) = (self.extent == Extent::Small, self.stats.is_some());
        let focus = self.focus.clone();
        icon_button("player-settings", IconName::Settings, Room::Open)
            .custom(light(cx))
            .accessibility_label("Speed, repeat, sound and subtitles")
            .tooltip("Speed, repeat, sound and subtitles")
            .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, _| {
                let menu = menu.action_context(focus.clone());
                let menu = Speed::all().enumerate().fold(menu, |menu, (at, speed)| {
                    let words = if speed == Speed::NORMAL {
                        "Normal speed".into()
                    } else {
                        speed_words(speed.factor())
                    };
                    let row = menu_row(words, IconName::Gauge).checked(speed == now);
                    menu.row(row.action(Box::new(ChooseSpeed(at))))
                });
                let repeat = menu_row("Repeat", IconName::Repeat).checked(at_end == AtEnd::Repeat);
                let menu = menu.separator();
                let menu = menu.row(repeat.action(Box::new(ToggleRepeat)));
                let menu = if walks {
                    let next = menu_row("Go on with the next file", IconName::ListVideo);
                    let next = next.checked(at_end == AtEnd::Next);
                    menu.row(next.action(Box::new(ToggleNext)))
                } else {
                    menu
                };
                let even = menu_row("Even volume", IconName::AudioLines);
                let even = even.checked(loudness == Loudness::Even);
                let menu = if has_sound {
                    menu.separator().row(even.action(Box::new(ToggleEven)))
                } else {
                    menu
                };
                let menu = if sounds.len() < 2 {
                    menu
                } else {
                    let sounds = sounds.iter().enumerate();
                    sounds.fold(menu, |menu, (at, name)| {
                        let row = menu_row(name.clone(), IconName::AudioLines).checked(at == track);
                        menu.row(row.action(Box::new(ChooseTrack(at))))
                    })
                };
                let menu = if words.is_empty() {
                    menu
                } else {
                    let none =
                        menu_row("No subtitles", IconName::CaptionsOff).checked(shown.is_none());
                    let menu = menu.separator();
                    let menu = menu.row(none.action(Box::new(ChooseSubtitles(None))));
                    words.iter().enumerate().fold(menu, |menu, (at, name)| {
                        let row =
                            menu_row(name.clone(), IconName::Captions).checked(shown == Some(at));
                        menu.row(row.action(Box::new(ChooseSubtitles(Some(at)))))
                    })
                };
                if is_small {
                    // There is no room for them.
                    return menu;
                }
                let stats = menu_row("Stats for nerds", IconName::ChartNoAxesColumn);
                let stats = stats.checked(has_stats);
                menu.separator().row(stats.action(Box::new(ToggleStats)))
            })
    }
}

fn name(sound: &SoundTrack) -> String {
    let name = track_name(sound.title.as_deref(), sound.language.as_deref());
    name.unwrap_or_else(|| sound.codec.clone())
}
