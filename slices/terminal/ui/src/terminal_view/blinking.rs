//! Lets the cursor blink, if the user wants that, and only where they type. Each change draws
//! the window again, so nothing blinks out of sight.

use std::time::Duration;

use gpui_kit::{Context, Window};
use onyx_terminal::Settings;
use onyx_ui::ActiveSettings as _;

use super::{State, TerminalView};

/// How long it is there, and then how long it is not.
const BEAT: Duration = Duration::from_millis(530);

impl TerminalView {
    /// Begins or ends it. Called with each frame.
    pub(super) fn blink(&mut self, window: &Window, cx: &mut Context<Self>) {
        let wanted = cx.settings::<Settings>().blinks
            && matches!(self.state, State::Running { .. })
            && self.focus.is_focused(window)
            && window.is_window_active()
            && !cx.reduce_motion();
        if !wanted {
            self.keep_cursor();
        } else if self.blinking.is_none() {
            self.blinking = Some(cx.spawn(async move |view, cx| {
                loop {
                    cx.background_executor().timer(BEAT).await;
                    let turned = view.update(cx, |view, cx| {
                        view.cursor_is_off = !view.cursor_is_off;
                        cx.notify();
                    });
                    if turned.is_err() {
                        return;
                    }
                }
            }));
        }
    }

    /// Shows the cursor, and lets the next beat begin now. Nobody wants to lose it while
    /// they type.
    pub(super) fn keep_cursor(&mut self) {
        (self.blinking, self.cursor_is_off) = (None, false);
    }
}
