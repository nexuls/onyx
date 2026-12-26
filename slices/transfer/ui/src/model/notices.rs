//! What the user is told: for a while in a corner, and later in a list.

use std::time::Duration;

use gpui_kit::Context;

use super::{Shown, Subject, TransferModel};
use crate::notice::{Notice, Offer};

/// How long a notice stays that needs no answer.
const READING: Duration = Duration::from_secs(8);
/// How many are remembered.
const MOST: usize = 30;

impl TransferModel {
    /// Shows trouble that another part of the app had. It stays until it is read.
    pub fn report(
        &mut self,
        title: impl Into<String>,
        line: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        self.notify(Notice::trouble(title, line), cx);
    }

    /// Shows a notice.
    pub(crate) fn notify(&mut self, notice: Notice, cx: &mut Context<Self>) {
        let id = self.next();
        let end = (!notice.trouble).then(|| {
            let reading = cx.background_executor().timer(READING);
            cx.spawn(async move |model, cx| {
                reading.await;
                let _ = model.update(cx, |model, cx| {
                    model.missed = true;
                    model.close_notice(id, cx);
                });
            })
        });
        self.told.truncate(MOST - 1);
        // An offer holds only for a while.
        self.told.push_front(Notice {
            offer: None,
            ..notice.clone()
        });
        self.notices.push(Shown {
            id,
            notice,
            _end: end,
        });
        cx.notify();
    }

    /// Takes a notice away.
    pub(crate) fn close_notice(&mut self, id: u64, cx: &mut Context<Self>) {
        self.notices.retain(|shown| shown.id != id);
        cx.notify();
    }

    /// Does what a notice offers.
    pub(crate) fn accept_offer(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(at) = self.notices.iter().position(|shown| shown.id == id) else {
            return;
        };
        match self.notices.remove(at).notice.offer {
            Some(Offer::Undo) => self.undo(cx),
            Some(Offer::Delete(items)) => self.delete_for_good(items, cx),
            Some(Offer::Discard(discard)) => self.ask(Subject::Discard(discard), cx),
            None => {}
        }
        cx.notify();
    }

    /// The offer means the last job. After another one it would be a lie.
    pub(super) fn withdraw_undo(&mut self) {
        self.notices
            .retain(|shown| shown.notice.offer != Some(Offer::Undo));
    }

    /// The user looks at everything that was told.
    pub(crate) fn read_all(&mut self, cx: &mut Context<Self>) {
        self.missed = false;
        cx.notify();
    }

    /// Forgets what was told. Whatever still waits for an answer stays on screen.
    pub(crate) fn forget_told(&mut self, cx: &mut Context<Self>) {
        self.told.clear();
        cx.notify();
    }
}
