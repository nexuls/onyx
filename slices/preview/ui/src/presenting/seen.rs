//! When the audience sees what belongs on the screen. Guests are told nothing before that.

use gpui_kit::{Context, Window};

use super::talk_view::TalkView;

impl TalkView {
    /// Says that the audience sees what belongs here, once this frame is on the screen.
    pub(super) fn tell_seen(&self, window: &mut Window, cx: &mut Context<Self>) {
        let talk = self.talk.read(cx);
        if talk.is_seen() {
            return;
        }
        let stand = talk.stand();
        let result = match stand.empty {
            Some(_) => Some(true),
            None => self.current.read(cx).result(cx),
        };
        if let Some(is_drawn) = result {
            cx.on_next_frame(window, move |view, _, cx| {
                (view.talk).update(cx, |talk, cx| talk.saw(stand, is_drawn, cx));
            });
        }
    }
}
