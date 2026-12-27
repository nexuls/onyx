//! The buttons over the film. They come with the pointer and leave after a while, together
//! with it, but stay while the film stands still.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::motion::transition;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    Action, AnyElement, Bounds, Context, Div, MouseMoveEvent, Pixels, Role, SharedString, Task,
    Window, black, div, linear_color_stop, linear_gradient, px, white,
};
use onyx_player::{Player, State};
use onyx_ui::components::{Room, icon_button};
use onyx_ui::tokens::{motion, space, text};

use super::{Extent, PlayerView};
use crate::actions::{CONTEXT, ToggleFullScreen, TogglePlay, ToggleSubtitles, ToggleTheatre};
use crate::pointer::hide_pointer;
use crate::time::{clock, is_long};

/// They leave when nothing has moved for so long.
const STAY: Duration = Duration::from_secs(3);

/// Below this width only the most important ones have room.
const NARROW: Pixels = px(420.0);

/// A line that the hand has not let go yet.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    Bar,
    Volume,
}

#[derive(Default)]
pub(super) struct Controls {
    /// Hidden until the pointer comes. A film that was just opened shows them once.
    is_shown: bool,
    /// The pointer is on them, and may be about to click.
    is_under_pointer: bool,
    leaving: Option<Task<()>>,
    /// Where the bar was drawn last.
    pub(super) bar: Bounds<Pixels>,
    /// Which part of the film the pointer is on.
    pub(super) pointed: Option<f32>,
    /// What is being dragged.
    pub(super) held: Option<Held>,
    pub(super) volume_bar: Bounds<Pixels>,
    /// The way to turn the loudness is there.
    pub(super) has_volume: bool,
}

impl PlayerView {
    /// They come, and leave again after a while.
    pub(super) fn show_controls(&mut self, cx: &mut Context<Self>) {
        self.controls.is_shown = true;
        self.controls.leaving = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(STAY).await;
            let _ = view.update(cx, |view, cx| {
                view.controls.leaving = None;
                view.controls.is_shown = false;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Whether they are there now.
    pub(super) fn has_controls(&self) -> bool {
        let controls = &self.controls;
        let is_going = self
            .player()
            .is_some_and(|player| matches!(player.state(), State::Playing | State::Waiting));
        !is_going
            // Nothing lies behind them.
            || self.is_song()
            || controls.is_shown
            || controls.is_under_pointer
            || controls.held.is_some()
    }

    pub(super) fn mouse_moved(
        &mut self,
        _: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_controls(cx);
        // Over a film the pointer leaves with them.
        let leaving = self.controls.leaving.take();
        self.controls.leaving = Some(cx.spawn_in(window, async move |view, cx| {
            if let Some(leaving) = leaving {
                leaving.await;
            }
            let _ = view.update_in(cx, |view, window, cx| {
                if !view.has_controls() && window.is_window_hovered() {
                    hide_pointer(window, cx);
                }
            });
        }));
    }

    pub(super) fn controls(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let target = if self.has_controls() { 1.0 } else { 0.0 };
        let there: f32 = transition("controls", target, motion::fast(), window, cx);
        let shade = |angle: f32| {
            linear_gradient(
                angle,
                linear_color_stop(black().opacity(0.0), 0.0),
                linear_color_stop(black().opacity(0.7), 1.0),
            )
        };
        let bottom = div()
            .id("player-controls")
            .role(Role::Toolbar)
            .aria_label("Player controls")
            .test_support()
            .absolute()
            .bottom_0()
            .left_0()
            .w_full()
            .px(space::MEDIUM)
            .pt(px(36.0))
            .pb(space::SMALL)
            .bg(shade(180.0))
            .on_hover(cx.listener(|view, is_over: &bool, _, cx| {
                view.controls.is_under_pointer = *is_over;
                cx.notify();
            }))
            // A click beside a button is none on the film.
            .occlude()
            .on_mouse_move(cx.listener(Self::mouse_moved))
            .child(self.bar(window, cx))
            .child(self.row(window, cx));
        let has_title = self.extent != Extent::Inside || !self.tools.is_empty();
        let top = has_title.then(|| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .px(space::MEDIUM)
                .pt(space::SMALL)
                .pb(px(36.0))
                .flex()
                .items_center()
                .gap(space::TIGHT)
                .bg(shade(0.0))
                .child(div().flex_1().min_w_0().truncate().child(self.title()))
                .children(self.tool_buttons(cx))
        });
        div()
            .absolute()
            .inset_0()
            .opacity(there)
            .text_color(white())
            .children(top)
            .when(self.player().is_some(), |it| it.child(bottom))
    }

    /// What the file says, or else its name.
    pub(super) fn title(&self) -> SharedString {
        let written = self.player().and_then(|player| player.film().title.clone());
        let name = || {
            let name = self.path().name();
            name.map_or_else(String::new, |name| name.display().to_string())
        };
        written.unwrap_or_else(name).into()
    }

    fn tool_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tools = self.tools.iter().enumerate().map(|(position, tool)| {
            let action = tool.action.boxed_clone();
            icon_button(("player-tool", position), tool.icon, Room::Bar)
                .custom(light(cx))
                .accessibility_label(tool.words)
                .tooltip(tool.words)
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |view, _, window, cx| {
                    view.focus(window, cx);
                    window.dispatch_action(action.boxed_clone(), cx);
                }))
                .into_any_element()
        });
        tools.collect()
    }

    fn row(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let is_narrow = self.room.size.width < NARROW;
        let state = self.player().map(Player::state);
        let (icon, words) = match state {
            Some(State::Playing | State::Waiting) => (IconName::Pause, "Pause"),
            Some(State::Ended) => (IconName::RotateCcw, "Play again"),
            Some(State::Paused | State::Failed) | None => (IconName::Play, "Play"),
        };
        let (theatre, full) = match self.extent {
            Extent::Inside => ("Fill the window", "Fill the screen"),
            Extent::Theatre => ("Leave the large view", "Fill the screen"),
            Extent::Full => ("Fill the window", "Leave the full screen"),
        };
        let full_icon = if self.extent == Extent::Full {
            IconName::Minimize
        } else {
            IconName::Maximize
        };
        div()
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .child(self.button(icon, words, &TogglePlay, cx))
            .child(self.volume(is_narrow, window, cx))
            .child(self.time(is_narrow))
            .child(div().flex_1())
            .children(self.words_button(cx))
            .child(self.menu(cx))
            .when(!is_narrow, |row| {
                row.child(self.button(IconName::RectangleHorizontal, theatre, &ToggleTheatre, cx))
            })
            .child(self.button(full_icon, full, &ToggleFullScreen, cx))
    }

    /// Only for films that have subtitles.
    fn words_button(&self, cx: &Context<Self>) -> Option<Button> {
        let is_on = self.words.chosen.is_some();
        let (icon, words) = if is_on {
            (IconName::Captions, "Hide subtitles")
        } else {
            (IconName::CaptionsOff, "Show subtitles")
        };
        let has_any = is_on || !self.choices().is_empty();
        has_any.then(|| self.button(icon, words, &ToggleSubtitles, cx))
    }

    /// Where it is, how long it is, and the name of the chapter.
    fn time(&self, is_narrow: bool) -> Div {
        let words = self.player().map(|player| {
            let (place, film) = (player.place(), player.film());
            let all = film.duration.unwrap_or_default();
            let time = match film.duration {
                Some(all) => format!("{} / {}", clock(place, is_long(all)), clock(all, false)),
                None => clock(place, false),
            };
            let chapter = film.chapter_at(place.min(all));
            match chapter.and_then(|chapter| chapter.title.as_ref()) {
                Some(title) if !is_narrow => format!("{time}  ·  {title}"),
                Some(_) | None => time,
            }
        });
        div()
            .min_w_0()
            .px(space::TIGHT)
            .truncate()
            .text_size(text::SMALL)
            .children(words)
    }

    /// A button that does the same as a key.
    pub(super) fn button(
        &self,
        icon: IconName,
        words: &'static str,
        command: &(impl Action + Clone),
        cx: &Context<Self>,
    ) -> Button {
        let (sent, focus) = (command.clone(), self.focus.clone());
        icon_button(words, icon, Room::Open)
            .custom(light(cx))
            .accessibility_label(words)
            .tooltip_with_action(words, command, Some(CONTEXT))
            .on_click(move |_, window, cx| {
                window.focus(&focus, cx);
                focus.dispatch_action(&sent, window, cx);
            })
    }
}

/// White on whatever the film shows, in every theme.
pub(super) fn light(cx: &gpui_kit::App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .foreground(white())
        .hover(white().opacity(0.16))
        .active(white().opacity(0.28))
}
