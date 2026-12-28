//! [`smooth_wheel`]: makes a mouse wheel scroll smoothly, everywhere in a window, and a
//! touchpad further when it is swiped fast.
//!
//! A wheel turns in notches, and GPUI moves the content by three lines at once for each.
//! Every list, page, editor and terminal handles that on its own, and some belong to the
//! Kit. So the notch is caught before any of them sees it, and handed on in small parts,
//! one in each frame. Whoever scrolls needs to know nothing about it.
//!
//! Touchpads send small steps themselves. These go on at once, but fast ones are made
//! longer, see [`Swipe`], and after the last one the content runs out, see [`Coast`].

use std::time::Instant;

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, MouseDownEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent,
    ScrollSource, Subscription, Window, canvas, point,
};

mod coast;
mod touchpad;
mod track;

use crate::ActiveSettings as _;

use coast::Coast;
use touchpad::Swipe;
use track::Track;

/// Lets the wheel scroll smoothly. Must be the first child of the root of a window, since
/// who is drawn first is asked first.
pub fn smooth_wheel(window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let wheel = window.use_keyed_state("smooth wheel", cx, |_, cx| Wheel::new(cx));
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let turned = wheel.clone();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if !phase.capture() || turned.read(cx).hands_on {
                    return;
                }
                let taken = match event.delta {
                    ScrollDelta::Lines(lines) => Wheel::turn(&turned, event, lines, window, cx),
                    ScrollDelta::Pixels(step) => Wheel::swipe(&turned, event, step, window, cx),
                };
                if taken {
                    cx.stop_propagation();
                }
            });
            // The click is meant for what is below the pointer now.
            window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
                if phase.capture() {
                    wheel.update(cx, |wheel, _| wheel.way = None);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// Whether scrolling runs smoothly. Turned off, content follows the hand and nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmoothScrolling(pub bool);

impl Default for SmoothScrolling {
    fn default() -> Self {
        Self(true)
    }
}

struct Wheel {
    /// What moves without a hand, if anything.
    way: Option<Way>,
    /// Whether the next frame was asked for already.
    goes_on: bool,
    /// What a touchpad did last.
    swipe: Swipe,
    /// Whether a part is being handed on, which must not be caught again.
    hands_on: bool,
    _keys: Subscription,
}

struct Way {
    /// The last one from the hand. All parts go to the place where it happened.
    event: ScrollEvent,
    drive: Drive,
}

enum Drive {
    /// Notches of a wheel, in lines. How high one is depends on who scrolls.
    Turned { x: Track, y: Track, at: Instant },
    /// A touchpad.
    Swiped(Coast),
}

impl Wheel {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            way: None,
            goes_on: false,
            swipe: Swipe::default(),
            hands_on: false,
            // A key can show another place, and the rest would lead away from there.
            _keys: cx.observe_keystrokes(|wheel, _, _, _| wheel.way = None),
        }
    }

    /// Whether the event was a notch, and will be handed on in parts.
    fn turn(
        this: &Entity<Self>,
        event: &ScrollEvent,
        lines: Point<f32>,
        window: &Window,
        cx: &mut App,
    ) -> bool {
        let now = cx.background_executor().now();
        let still = cx.reduce_motion() || !cx.settings::<SmoothScrolling>().0;
        if still || does_more(event) {
            this.update(cx, |wheel, _| wheel.way = None);
            return false;
        }
        this.update(cx, |wheel, _| {
            let (mut x, mut y, at) = match wheel.way.take().map(|way| way.drive) {
                Some(Drive::Turned { x, y, at }) => (x, y, at),
                Some(Drive::Swiped(_)) | None => (Track::default(), Track::default(), now),
            };
            x.add(lines.x);
            y.add(lines.y);
            wheel.way = Some(Way {
                event: event.clone(),
                drive: Drive::Turned { x, y, at },
            });
        });
        Self::go_on(this, window, cx);
        true
    }

    /// Whether another step of a touchpad goes on instead of this one.
    fn swipe(
        this: &Entity<Self>,
        event: &ScrollEvent,
        step: Point<Pixels>,
        window: &Window,
        cx: &mut App,
    ) -> bool {
        let now = cx.background_executor().now();
        let still = cx.reduce_motion() || !cx.settings::<SmoothScrolling>().0;
        // A finger on the screen holds the content itself, which must not run away. Other
        // systems send longer steps already, and more of them after the last.
        let is_touchpad = event.source == ScrollSource::Pointer && cfg!(target_os = "linux");
        let wanted = this.update(cx, |wheel, _| {
            let before = wheel.way.take();
            let gain = wheel.swipe.gain(step, now);
            if !is_touchpad || does_more(event) {
                return step;
            }
            let ahead = match before.map(|way| way.drive) {
                Some(Drive::Swiped(coast)) => coast.ahead(now),
                Some(Drive::Turned { .. }) | None => Point::default(),
            };
            let (wanted, ahead) = coast::repay(step * gain, ahead);
            if !still {
                let coast = Coast::new(wheel.swipe.speed(), gain, ahead, now);
                wheel.way = Some(Way {
                    event: event.clone(),
                    drive: Drive::Swiped(coast),
                });
            }
            wanted
        });
        Self::go_on(this, window, cx);
        if wanted == step {
            return false;
        }
        let other = ScrollEvent {
            delta: ScrollDelta::Pixels(wanted),
            ..event.clone()
        };
        let this = this.clone();
        // Nobody can be asked while this event is still on its way.
        window.defer(cx, move |window, cx| {
            Self::hand_on(&this, other, window, cx);
        });
        true
    }

    /// Gives an event to whoever is below it, past this one.
    fn hand_on(this: &Entity<Self>, event: ScrollEvent, window: &mut Window, cx: &mut App) {
        this.update(cx, |wheel, _| wheel.hands_on = true);
        window.dispatch_event(PlatformInput::Scroll(event), cx);
        this.update(cx, |wheel, _| wheel.hands_on = false);
    }

    /// Moves on in the next frame, if there is something to move.
    fn go_on(this: &Entity<Self>, window: &Window, cx: &mut App) {
        let asks = this.update(cx, |wheel, _| {
            wheel.way.is_some() && !std::mem::replace(&mut wheel.goes_on, true)
        });
        if !asks {
            return;
        }
        let this = this.clone();
        window.on_next_frame(move |window, cx| {
            let now = cx.background_executor().now();
            let part = this.update(cx, |wheel, _| {
                wheel.goes_on = false;
                let way = wheel.way.as_mut()?;
                let part = way.part(now);
                if way.is_over(now) {
                    wheel.way = None;
                }
                part
            });
            if let Some(part) = part {
                Self::hand_on_there(&this, part, window, cx);
            }
            Self::go_on(&this, window, cx);
        });
    }

    /// The same for a place where the pointer may no longer be.
    fn hand_on_there(this: &Entity<Self>, part: ScrollEvent, window: &mut Window, cx: &mut App) {
        let (pointer, held) = (window.mouse_position(), window.modifiers());
        let moved = part.position != pointer || part.modifiers != held;
        Self::hand_on(this, part, window, cx);
        if moved {
            // The window believes that the pointer is where the last event was.
            let back = ScrollEvent {
                position: pointer,
                modifiers: held,
                ..ScrollEvent::default()
            };
            Self::hand_on(this, back, window, cx);
        }
    }
}

/// With these held it often does something else than to scroll.
const fn does_more(event: &ScrollEvent) -> bool {
    event.modifiers.control || event.modifiers.platform
}

impl Way {
    /// What to scroll until now, if anything.
    fn part(&mut self, now: Instant) -> Option<ScrollEvent> {
        let delta = match &mut self.drive {
            Drive::Turned { x, y, at } => {
                let seconds = now.saturating_duration_since(*at).as_secs_f32();
                *at = now;
                ScrollDelta::Lines(point(x.advance(seconds), y.advance(seconds)))
            }
            Drive::Swiped(coast) => ScrollDelta::Pixels(coast.advance(now)?),
        };
        Some(ScrollEvent {
            delta,
            ..self.event.clone()
        })
    }

    fn is_over(&self, now: Instant) -> bool {
        match &self.drive {
            Drive::Turned { x, y, .. } => x.left == 0.0 && y.left == 0.0,
            Drive::Swiped(coast) => coast.is_over(now),
        }
    }
}

#[cfg(test)]
mod tests;
