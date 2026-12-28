//! The loudspeaker, and beside it the way to turn the loudness, which comes with the pointer.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::*;
use gpui_kit::{
    Bounds, Context, CursorStyle, Entity, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Role, ScrollDelta, ScrollEvent, Window, canvas, div, fill, point, px,
    size, white,
};
use onyx_player::Volume;
use onyx_ui::tokens::motion;

use super::PlayerView;
use super::bar::part_at;
use super::controls::Held;
use crate::actions::ToggleSound;
use crate::habits;

const WIDTH: Pixels = px(64.0);
const KNOB: Pixels = px(10.0);
/// Beside it, so that the knob is never cut off.
const ROOM: Pixels = px(8.0);

impl PlayerView {
    pub(super) fn volume(
        &self,
        is_narrow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let volume = habits::now(cx).volume;
        let (icon, words) = match volume.hundredths() {
            _ if volume.is_silent() => (IconName::VolumeX, "Sound on"),
            ..50 => (IconName::Volume1, "Sound off"),
            _ => (IconName::Volume2, "Sound off"),
        };
        let is_open = !is_narrow && (self.controls.has_volume || self.is_volume_held());
        let target = if is_open { 1.0 } else { 0.0 };
        let open: f32 = transition("volume", target, motion::fast(), window, cx);
        div()
            .id("volume")
            .flex()
            .items_center()
            .on_hover(cx.listener(|view, is_over: &bool, _, cx| {
                view.controls.has_volume = *is_over;
                cx.notify();
            }))
            .on_scroll(cx.listener(|view, event: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                let up = match event.delta {
                    ScrollDelta::Pixels(by) => by.y > px(0.0),
                    ScrollDelta::Lines(by) => by.y > 0.0,
                };
                let by = if up { 5 } else { -5 };
                view.turn_volume(|volume| volume.changed(by), cx);
            }))
            .child(self.button(icon, words, &ToggleSound, cx))
            .when(open > 0.0, |it| {
                it.child(
                    div()
                        .overflow_hidden()
                        .w((WIDTH + ROOM * 2.0) * open)
                        .child(self.volume_bar(volume, cx)),
                )
            })
    }

    fn is_volume_held(&self) -> bool {
        self.controls.held == Some(Held::Volume)
    }

    fn volume_bar(&self, volume: Volume, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let part = if volume.is_silent() {
            0.0
        } else {
            f32::from(volume.hundredths()) / 100.0
        };
        let this = cx.entity();
        let line = canvas(
            {
                let this = this.clone();
                move |bounds, _, cx| this.update(cx, |view, _| view.controls.volume_bar = bounds)
            },
            move |bounds, (), window, _| {
                let line = |part: f32| {
                    let corner = point(bounds.left(), bounds.center().y - px(1.5));
                    Bounds::new(corner, size(bounds.size.width * part, px(3.0)))
                };
                window.paint_quad(fill(line(1.0), white().opacity(0.3)));
                window.paint_quad(fill(line(part), white()));
                let middle = point(bounds.left() + bounds.size.width * part, bounds.center().y);
                let knob = Bounds::centered_at(middle, size(KNOB, KNOB));
                window.paint_quad(fill(knob, white()).corner_radii(KNOB / 2.0));
            },
        );
        div()
            .id("volume-bar")
            .role(Role::Slider)
            .aria_label("Volume")
            .aria_numeric_value(volume.hundredths().into())
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(100.0)
            .test_support()
            .flex_none()
            .w(WIDTH + ROOM * 2.0)
            .h(px(24.0))
            .px(ROOM)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    view.focus(window, cx);
                    view.controls.held = Some(Held::Volume);
                    let part = part_at(view.controls.volume_bar, event.position);
                    view.set_volume(Volume::at(part), cx);
                }),
            )
            .child(line.size_full())
            .children(self.is_volume_held().then(|| follow(&this)))
    }
}

/// Hears the mouse also outside, until it is let go.
fn follow(view: &Entity<PlayerView>) -> impl IntoElement + use<> {
    let view = view.clone();
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let moved = view.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase.bubble() {
                    moved.update(cx, |view, cx| {
                        let part = part_at(view.controls.volume_bar, event.position);
                        view.set_volume(Volume::at(part), cx);
                    });
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase.bubble() {
                    view.update(cx, |view, cx| {
                        view.controls.held = None;
                        cx.notify();
                    });
                }
            });
        },
    )
    .absolute()
}
