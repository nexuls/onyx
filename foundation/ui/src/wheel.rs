//! [`smooth_wheel`]: makes a mouse wheel scroll smoothly, everywhere in a window.
//!
//! A wheel turns in notches, and GPUI moves the content by three lines at once for each.
//! Every list, page, editor and terminal handles that on its own, and some belong to the
//! Kit. So the notch is caught before any of them sees it, and handed on in small parts,
//! one in each frame. Whoever scrolls needs to know nothing about it.
//!
//! Touchpads send small steps themselves, which pass as they are.

use std::time::Instant;

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, MouseDownEvent, PlatformInput, Point, ScrollDelta, ScrollEvent,
    Subscription, Window, canvas, point,
};

mod track;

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
                    ScrollDelta::Pixels(_) => {
                        turned.update(cx, |wheel, _| wheel.way = None);
                        false
                    }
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

struct Wheel {
    /// What moves without a hand, if anything.
    way: Option<Way>,
    /// Whether the next frame was asked for already.
    goes_on: bool,
    /// Whether a part is being handed on, which must not be caught again.
    hands_on: bool,
    _keys: Subscription,
}

struct Way {
    /// The last one from the hand. All parts go to the place where it happened.
    event: ScrollEvent,
    /// In lines. How high one is depends on who scrolls.
    x: Track,
    y: Track,
    /// When it was moved last.
    at: Instant,
}

impl Wheel {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            way: None,
            goes_on: false,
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
        let still = cx.reduce_motion();
        if still || does_more(event) {
            this.update(cx, |wheel, _| wheel.way = None);
            return false;
        }
        this.update(cx, |wheel, _| {
            let way = wheel.way.get_or_insert_with(|| Way {
                event: event.clone(),
                x: Track::default(),
                y: Track::default(),
                at: now,
            });
            way.event = event.clone();
            way.x.add(lines.x);
            way.y.add(lines.y);
        });
        Self::go_on(this, window, cx);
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
                if way.is_over() {
                    wheel.way = None;
                }
                Some(part)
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
    /// What to scroll until now.
    fn part(&mut self, now: Instant) -> ScrollEvent {
        let seconds = now.saturating_duration_since(self.at).as_secs_f32();
        self.at = now;
        let lines = point(self.x.advance(seconds), self.y.advance(seconds));
        ScrollEvent {
            delta: ScrollDelta::Lines(lines),
            ..self.event.clone()
        }
    }

    fn is_over(&self) -> bool {
        self.x.left == 0.0 && self.y.left == 0.0
    }
}

#[cfg(test)]
mod tests;
