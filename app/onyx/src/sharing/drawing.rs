//! Tells guests what is drawn on the slides, and where the lasers point (TLK-09).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{Context, Task};
use onyx_preview::Marks;

use super::{SharedTalk, whole};
use crate::talk_ink::{sent_lasers, sent_mark};

/// Guests are told that often at most. It is longer than a frame, so that the audience has got
/// to see it first.
const PAUSE: Duration = Duration::from_millis(30);

#[derive(Default)]
pub(super) struct Drawing {
    /// What was on each slide the last time. Most slides stay the same.
    told: BTreeMap<usize, Marks>,
    /// Tells it again in a moment.
    soon: Option<Task<()>>,
}

impl SharedTalk {
    /// The talk is shared from now on, perhaps with drawings from before.
    pub(super) fn tell_all_drawings(&mut self, cx: &mut Context<Self>) {
        self.drawing = Drawing::default();
        self.tell_drawings(cx);
    }

    /// Something is drawn, and more of it may follow at once.
    pub(super) fn tell_drawings_soon(&mut self, cx: &mut Context<Self>) {
        if self.drawing.soon.is_some() || !self.sharing.read(cx).is_shared() {
            return;
        }
        self.drawing.soon = Some(cx.spawn(async move |shared, cx| {
            cx.background_executor().timer(PAUSE).await;
            // Fails when the presentation has ended meanwhile.
            let _ = shared.update(cx, |shared, cx| {
                shared.drawing.soon = None;
                shared.tell_drawings(cx);
            });
        }));
    }

    fn tell_drawings(&mut self, cx: &mut Context<Self>) {
        for (slide, marks) in self.talk.drawn(cx) {
            let before = self.drawing.told.get(&slide);
            if before.is_some_and(|it| Arc::ptr_eq(it, &marks)) {
                continue;
            }
            let sent = marks.iter().map(|mark| sent_mark(mark)).collect();
            self.drawing.told.insert(slide, marks);
            self.sharing
                .update(cx, |it, cx| it.draw(whole(slide), sent, cx));
        }
        let dots = sent_lasers(self.talk.lasers(cx));
        self.sharing.update(cx, |it, cx| it.point(dots, cx));
    }
}
