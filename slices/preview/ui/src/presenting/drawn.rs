//! What is drawn in a talk, for those who show it in another place, and what a hand there does
//! (TLK-09).

use std::sync::Arc;

use gpui_kit::{App, Context, Subscription};
use onyx_preview::{Marks, Spot, Tool};

use super::Presentation;
use super::guest_talk::GuestTalk;
use super::hand::Hand;
use super::shared::TalkHandle;
use super::touch::{Touch, Whose};

/// Where the lasers point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lasers {
    /// The slide that they are on.
    pub slide: usize,
    /// That of the speaker.
    pub speaker: Option<Spot>,
    /// That of the guest who has control.
    pub guest: Option<Spot>,
}

impl Hand {
    /// Where its laser points.
    fn laser(&self) -> Option<Spot> {
        self.at.filter(|_| self.tool == Tool::Laser)
    }
}

impl Presentation {
    /// The lasers that are seen on a slide, and what they are called.
    pub(super) fn lasers(&self, slide: usize) -> Vec<(&'static str, &Hand, Spot)> {
        let ours = if self.role.is_guest() {
            // Their own one comes back from the speaker's computer.
            if self.others.slide != slide {
                return Vec::new();
            }
            &self.others.speaker
        } else {
            &self.hand
        };
        let all = [("Laser", ours), ("Laser of the guest", &self.others.guest)];
        let all = all.into_iter();
        all.filter_map(|(name, hand)| hand.laser().map(|at| (name, hand, at)))
            .collect()
    }
}

impl TalkHandle {
    /// The slides that something was drawn on, with what is there now. That includes what a
    /// hand is still drawing, so it changes all the time.
    #[must_use]
    pub fn drawn(&self, cx: &App) -> Vec<(usize, Marks)> {
        let talk = self.0.read(cx);
        let slide = talk.slide();
        let drafts = [&talk.hand, &talk.others.guest].into_iter();
        let drafts = drafts.filter_map(|it| it.draft(slide).cloned().map(Arc::new));
        let drafts: Vec<_> = drafts.collect();
        let others = talk.ink.slides().filter(|(it, _)| *it != slide);
        let mut drawn: Vec<_> = others.map(|(it, marks)| (it, Arc::clone(marks))).collect();
        let mut marks = talk.ink.on(slide);
        if !drafts.is_empty() {
            Arc::make_mut(&mut marks).extend(drafts);
        }
        drawn.push((slide, marks));
        drawn
    }

    /// Where the lasers point now.
    #[must_use]
    pub fn lasers(&self, cx: &App) -> Lasers {
        let talk = self.0.read(cx);
        Lasers {
            slide: talk.slide(),
            speaker: talk.hand.laser(),
            guest: talk.others.guest.laser(),
        }
    }

    /// The hand of a guest does this on the slide that is on.
    pub fn touch(&self, touch: Touch, cx: &mut App) {
        self.0.update(cx, |talk, cx| {
            talk.apply(Whose::Guest, talk.slide(), touch, cx);
        });
    }

    /// That hand is gone.
    pub fn rest(&self, cx: &mut App) {
        self.0.update(cx, Presentation::rest_guest);
    }
}

impl GuestTalk {
    /// The speaker's computer says that this is on a slide.
    pub fn draw(&self, slide: usize, marks: Marks, cx: &mut App) {
        self.handle().0.update(cx, |talk, cx| {
            talk.ink.show(slide, marks);
            cx.notify();
        });
    }

    /// It says where the lasers point.
    pub fn point(&self, lasers: Lasers, cx: &mut App) {
        self.handle().0.update(cx, |talk, cx| {
            let now = cx.background_executor().now();
            let others = &mut talk.others;
            others.slide = lasers.slide;
            let hands = [&mut others.speaker, &mut others.guest].into_iter();
            for (hand, at) in hands.zip([lasers.speaker, lasers.guest]) {
                hand.tool = Tool::Laser;
                if hand.at != at {
                    hand.point(at, now);
                }
            }
            cx.notify();
        });
    }

    /// Hears what the hand of the guest does. Nothing is drawn yet.
    pub fn on_touch<T: 'static>(
        &self,
        cx: &mut Context<T>,
        mut hear: impl FnMut(&mut T, &Touch, &mut Context<T>) + 'static,
    ) -> Subscription {
        cx.subscribe(&self.handle().0, move |this, _, touch: &Touch, cx| {
            hear(this, touch, cx);
        })
    }
}
