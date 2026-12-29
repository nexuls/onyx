//! What [`Visiting`] hears from the network, and what follows from it.

use std::time::Instant;

use gpui_kit::Context;
use onyx_guests::talk::{FromGuest, FromHost, SignalWords};
use onyx_guests::{Gone, Guest, Seat, Stage, Told};

use super::{Described, End, Phase, VisitEvent, Visiting};

impl Visiting {
    pub(super) fn hear(&mut self, told: Told, cx: &mut Context<Self>) {
        let Phase::On(visit) = &mut self.phase else {
            return;
        };
        match told {
            Told::Connected => {
                visit.lost = None;
                self.act(cx, Guest::connected);
            }
            Told::Direct => {}
            Told::Lost(why) => {
                visit.guest.lost();
                (visit.lost, visit.quality) = (Some(why), None);
                match why {
                    Gone::Over => self.end(End::Over),
                    Gone::Full => self.end(End::Full),
                    Gone::Nobody | Gone::Broken | Gone::NotMet(_) => {}
                }
            }
            Told::Said(FromHost::Slide {
                deck,
                slide,
                size,
                note,
            }) => {
                let slide = Described {
                    deck,
                    slide,
                    size,
                    note,
                };
                return cx.emit(VisitEvent::Described(slide));
            }
            Told::Said(words @ FromHost::Drawn { .. }) => {
                // It comes many times in a second, and nothing but the slide changes.
                self.act(cx, |guest, now| guest.hear(words, now));
                return cx.emit(VisitEvent::Drawn);
            }
            Told::Said(words) => self.act(cx, |guest, now| guest.hear(words, now)),
            Told::Picture(picture) => return cx.emit(VisitEvent::Picture(picture)),
            Told::Measured(quality) => visit.quality = Some(quality),
        }
        cx.notify();
    }

    pub(super) fn tick(&mut self, cx: &mut Context<Self>) {
        self.act(cx, Guest::tick);
        // The words about waiting come with time alone.
        if self.is_waiting_long(cx.background_executor().now()) {
            cx.notify();
        }
    }

    /// The guest tells something with one press.
    pub(crate) fn signal(&mut self, words: SignalWords, cx: &mut Context<Self>) {
        self.act(cx, |guest, now| guest.signal(words, now));
        cx.notify();
        // The buttons come back with time alone.
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Seat::REST).await;
            // Fails when the tab was closed meanwhile.
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// Has the rules do something, and says what follows from it.
    pub(super) fn act(
        &mut self,
        cx: &Context<Self>,
        act: impl FnOnce(&mut Guest, Instant) -> Option<FromGuest>,
    ) {
        let Phase::On(visit) = &mut self.phase else {
            return;
        };
        if let Some(words) = act(&mut visit.guest, cx.background_executor().now()) {
            visit.call.say(words);
        }
        if let Stage::Out(why) = visit.guest.stage() {
            let why = End::from(*why);
            self.end(why);
        }
    }

    /// Dropping the visit ends its network.
    fn end(&mut self, why: End) {
        self.phase = Phase::Over(why);
    }
}
