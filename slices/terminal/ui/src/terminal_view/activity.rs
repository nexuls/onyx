//! Keeps up with what the shell is doing, for the tab.

use std::time::Duration;

use gpui_kit::Context;
use gpui_kit::prelude::*;

use super::{Looking, Since, TerminalEvent, TerminalView};

/// How long a command runs before anyone needs to know.
const REST: Duration = Duration::from_millis(250);
/// After this time without a sign of the shell, nobody looks any more.
const LONGEST: Duration = Duration::from_secs(16);

impl TerminalView {
    /// Asks the system a moment after something happened. A shell writes when a
    /// command begins and when it ends, so nobody has to ask all the time.
    pub(super) fn look(&mut self, cx: &mut Context<Self>) {
        if let Looking::Yes { since, .. } = &mut self.looking
            && *since != Since::ToBeSure
        {
            *since = Since::Something;
            return;
        }
        self.look_after(REST, Since::Nothing, cx);
    }

    /// Looks after a while, and again after longer ones: a command may begin late and
    /// write nothing, when the computer is busy or the shell has something to do before.
    fn look_after(&mut self, rest: Duration, since: Since, cx: &mut Context<Self>) {
        let task = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(rest).await;
            let Ok(ask) = view.update(cx, |view, _| {
                // Whatever happens from now on may be missed.
                if let Looking::Yes { since, .. } = &mut view.looking {
                    *since = Since::Nothing;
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
                if view.terminal().is_none() {
                    return;
                }
                if let Some(found) = found
                    && found != view.activity
                {
                    view.activity = found;
                    cx.emit(TerminalEvent::ActivityChanged);
                }
                let happened = Since::Something;
                if matches!(looked, Looking::Yes { since, .. } if since == happened) {
                    view.look(cx);
                } else if rest < LONGEST {
                    view.look_after(rest * 2, Since::ToBeSure, cx);
                }
            });
        });
        self.looking = Looking::Yes { since, _task: task };
    }
}
