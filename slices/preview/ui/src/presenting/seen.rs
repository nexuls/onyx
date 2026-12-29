//! When the audience sees what belongs on the screen. Guests are told nothing before that.
//!
//! Each step has its own time: a window in sight draws at once, but a picture may take long.
//! So a window that is hidden is noticed soon, and a slow slide is still waited for.

use gpui_kit::{App, Context, Entity, Subscription, Window};

use super::shared::Needs;
use super::slide_view::SlideView;
use super::talk_view::TalkView;
use super::windows::Part;

impl TalkView {
    /// Says that the audience sees what belongs here, once this frame is on the screen.
    pub(super) fn tell_seen(&self, window: &mut Window, cx: &mut Context<Self>) {
        let talk = self.talk.read(cx);
        if talk.is_seen() {
            return;
        }
        let stand = talk.stand();
        let needs = if let Some(is_drawn) = self.result(cx) {
            cx.on_next_frame(window, move |view, _, cx| {
                (view.talk).update(cx, |talk, cx| talk.saw(stand, is_drawn, cx));
            });
            Needs::Frame
        } else {
            Needs::Picture
        };
        self.talk.update(cx, |talk, cx| talk.wait_for(needs, cx));
    }

    /// Hears of a picture also while the window is not drawn.
    pub(super) fn watch_picture(
        current: &Entity<SlideView>,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.observe(current, |view, _, cx| {
            if view.part == Part::Audience && view.result(cx).is_some() {
                view.talk.update(cx, |talk, cx| talk.has_picture(cx));
            }
        })
    }

    /// Whether what belongs here could be drawn, as soon as that is known.
    fn result(&self, cx: &App) -> Option<bool> {
        match self.talk.read(cx).stand().empty {
            Some(_) => Some(true),
            None => self.current.read(cx).result(cx),
        }
    }
}
