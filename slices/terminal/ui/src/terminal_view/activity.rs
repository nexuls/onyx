//! Keeps up with what the shell is doing, for the tab.

use std::time::Duration;

use gpui_kit::Context;
use gpui_kit::prelude::*;

use super::{Looking, TerminalEvent, TerminalView};

/// How long a command runs before anyone needs to know.
const REST: Duration = Duration::from_millis(250);

impl TerminalView {
    /// Asks the system a moment after something happened. A shell writes when a
    /// command begins and when it ends, so nobody has to ask all the time.
    pub(super) fn look(&mut self, cx: &mut Context<Self>) {
        if let Looking::Yes { again, .. } = &mut self.looking {
            *again = true;
            return;
        }
        let task = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(REST).await;
            let Ok(ask) = view.update(cx, |view, _| {
                // Whatever happens from now on may be missed.
                if let Looking::Yes { again, .. } = &mut view.looking {
                    *again = false;
                }
                view.terminal().map(onyx_terminal::Terminal::activity)
            }) else {
                return;
            };
            let found = match ask {
                Some(ask) => Some(cx.background_spawn(async move { ask() }).await),
                None => None,
            };
            let _ = view.update(cx, |view, cx| {
                let looked = std::mem::replace(&mut view.looking, Looking::No);
                // It may have ended meanwhile.
                if let Some(found) = found.filter(|_| view.terminal().is_some())
                    && found != view.activity
                {
                    view.activity = found;
                    cx.emit(TerminalEvent::ActivityChanged);
                }
                if matches!(looked, Looking::Yes { again: true, .. }) {
                    view.look(cx);
                }
            });
        });
        self.looking = Looking::Yes {
            again: false,
            _task: task,
        };
    }
}
