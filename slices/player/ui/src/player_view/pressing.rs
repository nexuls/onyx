//! Space and the button of the mouse: pressed shortly they play and pause, and held they let
//! the film go twice as fast (PLY-04).

use std::time::Duration;

use gpui_kit::{Context, KeyUpEvent, MouseDownEvent, MouseUpEvent, Task, Window};

use super::PlayerView;
use super::sign::Sign;
use crate::actions::PressSpace;
use onyx_player::State;

/// Longer than this is held.
const SHORT: Duration = Duration::from_millis(450);

pub(super) struct Pressed {
    with: With,
    /// It goes twice as fast already.
    is_held: bool,
    _waiting: Task<()>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum With {
    Space,
    Mouse,
}

impl PlayerView {
    pub(super) const fn is_hurried(&self) -> bool {
        matches!(self.pressed, Some(Pressed { is_held: true, .. }))
    }

    fn press(&mut self, with: With, cx: &Context<Self>) {
        // A key that is held presses itself again and again.
        if self.pressed.is_some() {
            return;
        }
        let waiting = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(SHORT).await;
            let _ = view.update(cx, |view, cx| {
                let is_playing =
                    (view.player()).is_some_and(|player| matches!(player.state(), State::Playing));
                if let Some(pressed) = view.pressed.as_mut().filter(|_| is_playing) {
                    pressed.is_held = true;
                    view.act(cx, |player| player.hurry(true));
                }
            });
        });
        self.pressed = Some(Pressed {
            with,
            is_held: false,
            _waiting: waiting,
        });
    }

    /// True if it was only a short press.
    fn release(&mut self, with: With, cx: &mut Context<Self>) -> bool {
        let Some(pressed) = self.pressed.take_if(|pressed| pressed.with == with) else {
            return false;
        };
        if pressed.is_held {
            self.act(cx, |player| player.hurry(false));
        }
        !pressed.is_held
    }

    pub(super) fn press_space(&mut self, _: &PressSpace, _: &mut Window, cx: &mut Context<Self>) {
        self.press(With::Space, cx);
    }

    pub(super) fn key_up(&mut self, event: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "space" && self.release(With::Space, cx) {
            self.toggle_play(cx);
        }
    }

    pub(super) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus(window, cx);
        cx.stop_propagation();
        if event.click_count == 2 {
            // Takes back what the first of the two did.
            self.toggle_play(cx);
            self.sign = None;
            self.toggle_full_screen(cx);
        } else {
            self.press(With::Mouse, cx);
        }
    }

    /// Also when it is let go somewhere else.
    pub(super) fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.release(With::Mouse, cx) {
            self.toggle_play(cx);
        }
    }

    /// Stops it, or lets it go on.
    pub fn toggle_play(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.player().map(onyx_player::Player::state) else {
            return;
        };
        match state {
            State::Playing | State::Waiting => {
                self.act(cx, onyx_player::Player::pause);
                self.show_sign(Sign::Pause, cx);
            }
            // Where nothing could be read, it tries again.
            State::Paused | State::Ended | State::Cut | State::Failed => {
                self.play(cx);
                self.show_sign(Sign::Play, cx);
            }
        }
        self.show_controls(cx);
    }
}
