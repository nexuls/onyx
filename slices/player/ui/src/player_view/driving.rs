//! Lets the film go on. The view sleeps until the next picture is due, and draws only then:
//! a film with 30 pictures in a second costs 30 frames of the window, and a paused one none.
//!
//! With 60 pictures in a second that is not good enough. A picture that comes a millisecond
//! too late waits for the next refresh of the screen, where already another one is due. So
//! such films look for their next picture at each refresh, as long as they are drawn.

use std::time::{Duration, Instant};

use gpui_kit::{Context, Window};
use onyx_player::State;

use super::PlayerView;

/// Pictures that stay shorter than this, in seconds, are tied to the screen.
const FAST: f64 = 1.0 / 40.0;

/// After this time the film is not drawn any more, and has to wake up by itself.
const UNSEEN: Duration = Duration::from_millis(150);

impl PlayerView {
    /// Begins to sleep from picture to picture, now that something has changed.
    pub(super) fn drive(&mut self, cx: &mut Context<Self>) {
        self.keep_awake(cx);
        self.note_place(cx);
        self.announce(cx);
        cx.notify();
        self.driver = Some(cx.spawn(async move |view, cx| {
            loop {
                // Fails when the view is gone.
                let Ok(Some(rest)) = view.update(cx, Self::wake) else {
                    return;
                };
                cx.background_executor().timer(rest).await;
            }
        }));
    }

    /// Goes on, unless the screen sees to that.
    fn wake(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        if self.refreshed.is_some_and(|last| last.elapsed() < UNSEEN) {
            return Some(UNSEEN);
        }
        self.go_on(cx)
    }

    /// Looks for the next picture at the next refresh, if the film needs that. Called
    /// whenever it is drawn.
    pub(super) fn follow_screen(&mut self, window: &Window, cx: &Context<Self>) {
        self.drawn = Some(Instant::now());
        self.wait_for_screen(window, cx);
    }

    fn wait_for_screen(&mut self, window: &Window, cx: &Context<Self>) {
        let is_fast = self.player().is_some_and(|player| {
            let vision = player.film().vision.as_ref();
            let time = vision.map(|vision| vision.rate.time() / player.speed().factor());
            player.state() == State::Playing && time.is_some_and(|time| time < FAST)
        });
        let is_drawn = self.drawn.is_some_and(|last| last.elapsed() < UNSEEN);
        if self.waits_for_screen || !is_fast || !is_drawn {
            return;
        }
        self.waits_for_screen = true;
        let view = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                view.waits_for_screen = false;
                view.refreshed = Some(Instant::now());
                view.go_on(cx);
                view.wait_for_screen(window, cx);
            });
        });
    }

    /// Goes on to this moment, and says how long nothing will change.
    fn go_on(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        let before = self.picture();
        let player = self.player_mut()?;
        let (state, second) = (player.state(), player.place().as_millis() / 200);
        player.tick(Instant::now());
        // Without a new picture there is still the bar.
        let has_ended = player.state() != state && player.state() == State::Ended;
        let has_moved = player.state() != state || player.place().as_millis() / 200 != second;
        let rest = player.rest(Instant::now());
        if has_moved {
            if player.state() != state {
                self.keep_awake(cx);
            }
            self.note_place(cx);
            self.announce(cx);
            cx.notify();
        }
        self.exchange(before, cx);
        if has_ended {
            self.ended(cx);
        }
        rest
    }
}
