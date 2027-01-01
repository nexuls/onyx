//! Shows what another program or another start of Onyx has asked for.

use gpui_kit::{Context, Window};
use onyx_platform::bring_to_front;
use onyx_platform::together::Arrival;

use super::Shell;

impl Shell {
    /// Opens each folder in a tab of the explorer, and brings the window to the front.
    /// Without any folder, the window comes as it was left.
    pub(crate) fn arrive(&mut self, arrival: Arrival, window: &mut Window, cx: &mut Context<Self>) {
        if !arrival.places.is_empty() {
            // A question stays on top, and the folders wait below it.
            if !self.questions.read(cx).asks() {
                self.close_dialog(window, cx);
                self.show_explorer(window, cx);
            }
            self.explorer.update(cx, |files, cx| {
                files.arrive(arrival.places, window, cx);
            });
            self.focus_top(window, cx);
        }
        let shown = arrival
            .token
            .is_some_and(|token| bring_to_front(window, &token));
        if !shown {
            window.activate_window();
        }
    }
}
