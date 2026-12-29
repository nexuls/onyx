//! What a guest sees of drawings, and what their hand does (TLK-09).

use std::time::Duration;

use gpui_kit::Context;
use onyx_guests::talk::Touch;
use onyx_guests::{Board, Guest, Seat};

use super::{Phase, Visiting};

/// What the hand does is sent that often at most. A line looks smooth with it, and a slow
/// connection has time for it.
const PAUSE: Duration = Duration::from_millis(30);

impl Visiting {
    /// What is drawn on the slides. `None` if the speaker's computer does not tell.
    #[must_use]
    pub fn board(&self) -> Option<&Board> {
        self.seat()?.0.board()
    }

    /// Whether the speaker's computer hears what the hand does on the slide.
    #[must_use]
    pub fn may_draw(&self) -> bool {
        self.seat()
            .is_some_and(|(seat, is_in)| is_in && Seat::can_touch(seat))
    }

    /// The hand of the guest does this. It goes to the speaker, and nothing is drawn here.
    pub fn touch(&mut self, touch: Touch, cx: &mut Context<Self>) {
        let Phase::On(visit) = &mut self.phase else {
            return;
        };
        visit.guest.touch(touch);
        if visit.hand.is_some() {
            return;
        }
        self.send_touches();
        let hand = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PAUSE).await;
                // Ends when there was nothing, or when the tab was closed.
                if !this
                    .update(cx, |this, _| this.send_touches())
                    .unwrap_or(false)
                {
                    break;
                }
            }
            let _ = this.update(cx, |this, _| {
                if let Phase::On(visit) = &mut this.phase {
                    visit.hand = None;
                }
            });
        });
        if let Phase::On(visit) = &mut self.phase {
            visit.hand = Some(hand);
        }
    }

    /// Whether there was anything.
    fn send_touches(&mut self) -> bool {
        let Phase::On(visit) = &mut self.phase else {
            return false;
        };
        let touches = Guest::touches(&mut visit.guest);
        let is_any = !touches.is_empty();
        for touch in touches {
            visit.call.say(touch);
        }
        is_any
    }
}
