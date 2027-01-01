//! Gives the mouse to the page.

use gpui_kit::{
    Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    ScrollDelta, ScrollEvent, Window,
};
use onyx_web::{Button, Order};

use super::WebView;
use super::keys::held;

/// How far browsers go for a line of the wheel. A notch has three.
const LINE: f64 = 34.0;

/// The steps of the size, as browsers have them.
const SIZES: [f64; 13] = [
    0.3, 0.5, 0.67, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0,
];

impl WebView {
    /// A place of the window in the pixels of the page.
    fn at(&self, place: Point<Pixels>) -> (f64, f64) {
        let from = self.place.get().origin;
        let side = |to: Pixels, from: Pixels| f64::from(f32::from(to - from)) / self.zoom;
        (side(place.x, from.x), side(place.y, from.y))
    }

    pub(super) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        match event.button {
            MouseButton::Navigate(way) => {
                let back = way == gpui_kit::NavigationDirection::Back;
                self.send(if back { Order::Back } else { Order::Forward }, cx);
            }
            button @ (MouseButton::Left | MouseButton::Right | MouseButton::Middle) => {
                let held = event.modifiers;
                let is_middle = button == MouseButton::Middle;
                self.meant_behind = (held.secondary(cx) || is_middle) && !held.shift;
                self.pressed = Some(button);
                self.press(button, true, event.position, event.modifiers, cx);
            }
        }
    }

    pub(super) fn mouse_up(&mut self, event: &MouseUpEvent, cx: &Context<Self>) {
        if self.pressed.take_if(|it| *it == event.button).is_some() {
            self.press(event.button, false, event.position, event.modifiers, cx);
        }
    }

    fn press(
        &self,
        button: MouseButton,
        down: bool,
        place: Point<Pixels>,
        modifiers: Modifiers,
        cx: &Context<Self>,
    ) {
        let button = match button {
            MouseButton::Left => Button::Left,
            MouseButton::Middle => Button::Middle,
            MouseButton::Right => Button::Right,
            MouseButton::Navigate(_) => return,
        };
        let order = Order::Press {
            button,
            down,
            at: self.at(place),
            held: held(modifiers),
        };
        self.send(order, cx);
    }

    /// Also hears of moves outside while a button is held, as when text is selected.
    pub(super) fn mouse_move(&mut self, event: &MouseMoveEvent, cx: &Context<Self>) {
        if event.pressed_button.is_none() {
            self.pressed = None;
        }
        let order = Order::Move {
            at: self.at(event.position),
            held: held(event.modifiers),
        };
        self.send(order, cx);
    }

    pub(super) fn scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let (x, y) = match event.delta {
            ScrollDelta::Lines(by) => (f64::from(by.x) * LINE, f64::from(by.y) * LINE),
            ScrollDelta::Pixels(by) => (f64::from(f32::from(by.x)), f64::from(f32::from(by.y))),
        };
        cx.stop_propagation();
        if event.modifiers.control {
            if y.abs() > 0.5 {
                self.resize(y > 0.0, cx);
            }
            return;
        }
        let order = Order::Scroll {
            by: (x / self.zoom, y / self.zoom),
            at: self.at(event.position),
            held: held(event.modifiers),
        };
        self.send(order, cx);
    }

    /// Shows the page a step larger or smaller.
    pub(super) fn resize(&mut self, larger: bool, cx: &mut Context<Self>) {
        let mut sizes = SIZES.into_iter();
        let next = if larger {
            sizes.find(|size| *size > self.zoom + 0.01)
        } else {
            sizes.rfind(|size| *size < self.zoom - 0.01)
        };
        self.zoom = next.unwrap_or(self.zoom);
        cx.notify();
    }
}
