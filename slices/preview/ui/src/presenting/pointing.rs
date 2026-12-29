//! What the mouse does on a slide: go on, point, draw, or begin words.

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, ScrollEvent,
    Stateful, Window, px,
};
use onyx_preview::{Form, Move, Spot, Tool};

use super::pointer::hide_pointer;
use super::slide_view::SlideView;
use crate::turning::way_down;

impl SlideView {
    /// The whole room belongs to the slide, so that nobody has to aim.
    pub(super) fn hear(view: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        view.on_mouse_down(MouseButton::Left, cx.listener(Self::down))
            .on_mouse_up(MouseButton::Left, cx.listener(|view, _, _, cx| view.up(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|view, _, _, cx| view.up(cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|view, _, _, cx| view.click(Move::Back, cx)),
            )
            .on_click(cx.listener(|view, _, _, cx| view.click(Move::On, cx)))
            .on_mouse_move(cx.listener(Self::moved))
            .on_scroll(cx.listener(Self::wheel))
    }

    /// The pointer may have left the slide. `on_hover` would not do: to hide the pointer
    /// looks like a key to GPUI, and then nothing counts as hovered.
    pub(super) fn is_at(&self, at: Point<Pixels>) -> bool {
        self.spot(at).is_some()
    }

    /// Goes on or back, unless the hand draws.
    fn click(&self, way: Move, cx: &mut Context<Self>) {
        self.talk.update(cx, |talk, cx| {
            if !talk.hand.tool.draws() {
                talk.go(way, cx);
            }
        });
    }

    /// The place on the slide, if it is on it.
    fn spot(&self, at: Point<Pixels>) -> Option<Spot> {
        let (sheet, scale) = self.sheet()?;
        let within = at - sheet.origin;
        sheet.contains(&at).then(|| Spot {
            x: f32::from(within.x) / scale,
            y: f32::from(within.y) / scale,
        })
    }

    fn down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let tool = self.talk.read(cx).hand.tool;
        if !tool.draws() {
            return;
        }
        // The keys stay where they are, or go to the words.
        window.prevent_default();
        if self.is_writing() {
            // Beside the words, a click only ends them.
            return self.finish_writing(window, cx);
        }
        let Some(spot) = self.spot(event.position) else {
            return;
        };
        if self.shown != self.talk.read(cx).slide() {
            // The next one is on its way, and nobody means this one any more.
            return;
        }
        if tool == Tool::Text {
            self.write(spot, window, cx);
        } else {
            window.focus(&self.focus, cx);
            self.talk.update(cx, |talk, cx| talk.press(spot, cx));
        }
    }

    fn up(&self, cx: &mut Context<Self>) {
        self.talk.update(cx, |talk, cx| {
            if talk.hand.is_busy() {
                talk.lift(cx);
            }
        });
    }

    fn moved(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let spot = self.spot(event.position);
        let form = if event.modifiers.shift {
            Form::Even
        } else {
            Form::Free
        };
        let is_replaced = self.talk.update(cx, |talk, cx| {
            talk.point(spot, cx);
            if event.pressed_button.is_none() && talk.hand.is_busy() {
                // It was let go where nobody here could see it.
                talk.lift(cx);
            }
            if let (true, Some(spot)) = (talk.hand.is_busy(), spot) {
                talk.pull(spot, form, cx);
            }
            // The dot of a guest comes late, and the hand needs something to follow.
            match talk.hand.tool {
                Tool::Laser => !talk.role.is_guest(),
                Tool::Eraser => true,
                Tool::Pointer | Tool::Pen | Tool::Text | Tool::Shape => false,
            }
        });
        if spot.is_some() && is_replaced {
            hide_pointer(window, cx);
        }
    }

    fn wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let way = way_down(event, window);
        let now = cx.background_executor().now();
        if way != px(0.0) && self.turning.goes_on(event, way, now) {
            let way = if way > px(0.0) { Move::On } else { Move::Back };
            self.talk.update(cx, |talk, cx| talk.go(way, cx));
        }
    }
}
