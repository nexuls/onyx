//! The menu with the speeds, and with the sounds of films that have several.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, Context};
use onyx_player::{SoundTrack, Speed};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::{MenuCommands as _, menu_row};

use super::PlayerView;
use super::controls::light;
use super::sign::speed_words;
use crate::actions::{ChooseSpeed, ChooseTrack};

impl PlayerView {
    pub(super) fn menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let player = self.player();
        let now = player.map_or(Speed::NORMAL, |player| player.look().speed);
        let track = player.map_or(0, onyx_player::Player::track);
        let sounds = player.map(|player| player.film().sounds.iter().map(name).collect());
        let sounds: Vec<String> = sounds.unwrap_or_default();
        let focus = self.focus.clone();
        icon_button("player-settings", IconName::Settings, Room::Open)
            .custom(light(cx))
            .accessibility_label("Speed and sound")
            .tooltip("Speed and sound")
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
                if sounds.len() < 2 {
                    return menu;
                }
                sounds
                    .iter()
                    .enumerate()
                    .fold(menu.separator(), |menu, (at, name)| {
                        let row = menu_row(name.clone(), IconName::AudioLines).checked(at == track);
                        menu.row(row.action(Box::new(ChooseTrack(at))))
                    })
            })
    }
}

/// What the file calls a sound, with its language.
fn name(sound: &SoundTrack) -> String {
    match (&sound.title, &sound.language) {
        (Some(title), Some(language)) => format!("{title} ({language})"),
        (Some(one), None) | (None, Some(one)) => one.clone(),
        (None, None) => sound.codec.clone(),
    }
}
