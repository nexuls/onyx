//! What stands in the middle of the line: the most lively thing that there is to tell.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::progress::Progress as Bar;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::transparent_black;
use gpui_kit::{AnyElement, Context, Div, Role, SharedString, Stateful, Window, div, px};
use onyx_player_ui::PlayerView;
use onyx_preview_ui::TalkNow;
use onyx_settings::General;
use onyx_transfer_ui::Activity;
use onyx_ui::components::{CapacityBar, Room, icon_button};
use onyx_ui::tokens::{button, radius, space, text};
use onyx_ui::{ActiveStrata as _, Hover, ToHsla as _, hover_on_base, with_key};

use super::{Foot, Playing, Said};
use crate::settings::OpenSettings;

impl Foot {
    /// A talk comes first, since people wait for it. Then work, since it ends. Then what is heard, and the drive when all is quiet.
    pub(super) fn middle(&self, general: &General, cx: &Context<Self>) -> Option<AnyElement> {
        if general.foot_activity {
            if let Some(talk) = onyx_preview_ui::talk_now(cx) {
                return Some(Self::talk(talk, cx).into_any_element());
            }
            if let Some(activity) = &self.activity {
                return Some(Self::work(activity, cx).into_any_element());
            }
            let film = self.film.as_ref();
            if let Some((film, said)) = film.and_then(|film| Some((film, film.said.as_ref()?))) {
                return Some(Self::track(film, said, cx).into_any_element());
            }
        }
        let folder = self.folder.as_ref().filter(|_| general.foot_space)?;
        let (volume, vein) = self.sources.places.read(cx).drive_of(folder)?;
        let capacity = volume.capacity?;
        let (name, free) = (&volume.name, capacity.free());
        let tip = SharedString::from(format!("{name}: {free} free of {}", capacity.total()));
        let room = lines(
            "foot-space",
            format!("{free} free").into(),
            CapacityBar::new(format!("Space on {name}"), capacity, vein),
            cx,
        );
        let room = room.role(Role::Group).aria_label("Free space");
        let room = room.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx));
        Some(room.test_support().into_any_element())
    }

    /// The talk that goes on, and the way back to it.
    fn talk(talk: TalkNow, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let words = format!("Presenting {} / {}", talk.slide + 1, talk.count);
        let words = SharedString::from(words);
        div()
            .id("foot-talk")
            .role(Role::Button)
            .aria_label(words.clone())
            .size_full()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .text_size(text::SMALL)
            .text_color(palette.muted.hsla())
            .hover(|line| line.text_color(palette.text.hsla()))
            .cursor_pointer()
            .tooltip(|window, cx| Tooltip::new("Back to the speaker view").build(window, cx))
            .on_click(|_, _, cx| onyx_preview_ui::show_speaker_view(cx))
            .child(Icon::new(IconName::Presentation).with_size(px(12.0)))
            .child(div().min_w_0().truncate().child(words))
            .test_support()
    }

    /// The jobs, and the way to all about them.
    fn work(activity: &Activity, cx: &Context<Self>) -> impl IntoElement + use<> {
        let words = SharedString::from(activity.words.clone());
        let bar = Bar::new("foot-progress")
            .xsmall()
            .color(cx.strata().palette().accent.hsla())
            .accessibility_label("Progress")
            .map(|bar| match activity.part {
                Some(part) => bar.value(part * 100.0),
                None => bar.loading(true),
            });
        let tip = words.clone();
        lines("foot-work", words.clone(), bar, cx)
            .role(Role::Button)
            .aria_label(words)
            .cursor_pointer()
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(|foot, _, window, cx| {
                let questions = &foot.sources.questions;
                questions.update(cx, |view, cx| view.toggle_list(window, cx));
            }))
            .test_support()
    }

    /// What plays: a button to stop it, and its title, which leads to its tab.
    fn track(film: &Playing, said: &Said, cx: &Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let (icon, words) = if said.goes_on {
            (IconName::Pause, "Pause what is playing")
        } else {
            (IconName::Play, "Play on")
        };
        let view = film.view.clone();
        let stop = icon_button("foot-play", icon, Room::Bar)
            .accessibility_label(words)
            .tooltip(words)
            .on_click(move |_, _, cx| {
                // Fails only while its tab closes.
                let _ = view.update(cx, PlayerView::toggle_play);
            });
        let kind = if said.is_song {
            IconName::Music
        } else {
            IconName::Film
        };
        let (view, tip) = (film.view.clone(), said.title.clone());
        let title = div()
            .id("foot-track")
            .role(Role::Button)
            .aria_label(format!("Show {}", said.title))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .text_size(text::SMALL)
            .text_color(palette.muted.hsla())
            .hover(|title| title.text_color(palette.text.hsla()))
            .cursor_pointer()
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(move |foot, _, window, cx| {
                if let Some(film) = view.upgrade() {
                    // Fails only while the window closes.
                    let _ = foot.shell.update(cx, |shell, cx| {
                        shell.show_film(&film, window, cx);
                    });
                }
            }))
            .child(Icon::new(kind).with_size(px(12.0)))
            .child(div().min_w_0().truncate().child(said.title.clone()))
            .test_support();
        div()
            .size_full()
            .flex()
            .items_center()
            .child(stop)
            .child(title)
    }

    /// With its name if nothing else is beside it.
    pub(super) fn settings_button(
        named: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let hover = Hover::new("settings-row", window, cx);
        let tip = with_key("Settings", &OpenSettings, cx);
        div()
            .id("settings-row")
            .role(Role::Button)
            .aria_label("Settings")
            .tab_index(0)
            .flex_none()
            .h(button::BAR)
            .px(space::SMALL - px(1.0))
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|row| row.border_color(palette.accent.hsla()))
            .flex()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .bg(hover_on_base(&palette).opacity(hover.amount()))
            .text_sm()
            .text_color(palette.muted.hsla())
            .cursor_pointer()
            .on_hover(hover.listener())
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(cx.listener(|foot, _, window, cx| {
                // Fails only while the window closes.
                let _ = foot
                    .shell
                    .update(cx, |shell, cx| shell.toggle_settings(window, cx));
            }))
            .child(Icon::new(IconName::Settings).with_size(px(16.0)))
            .children(named.then_some("Settings"))
            .test_support()
    }
}

/// Words above a bar, with the room that both need.
fn lines(
    id: &'static str,
    words: SharedString,
    bar: impl IntoElement,
    cx: &Context<Foot>,
) -> Stateful<Div> {
    div()
        .id(id)
        .size_full()
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(2.0))
        .text_size(px(11.0))
        .line_height(px(14.0))
        .text_color(cx.strata().palette().muted.hsla())
        .child(div().truncate().child(words))
        .child(bar)
}
