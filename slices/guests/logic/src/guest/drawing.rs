//! What a guest sees of drawings, and what their own hand does (TLK-09).

use std::time::Instant;

use onyx_talk::{Change, FromGuest, Touch};

use super::{Guest, Seat};
use crate::board::Board;
use crate::visit::AGAIN;

/// What is drawn, as far as it is known, and the hand on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Sight {
    /// `None` until the host tells of drawings, which an older one never does.
    board: Option<Board>,
    /// Of the last change.
    change: u32,
    /// Something was missed, and everything was asked for then.
    asked: Option<Instant>,
    /// Of the last touch.
    touch: u32,
    /// What the hand did and was not sent yet, with what they saw at that time.
    later: Vec<(u32, Touch)>,
}

impl Seat {
    /// What is drawn on the slides. `None` if the host does not tell, and then a guest cannot
    /// draw either.
    #[must_use]
    pub const fn board(&self) -> Option<&Board> {
        self.sight.board.as_ref()
    }

    /// Takes a change, if it is the next one. Otherwise asks for everything.
    pub(super) fn see(&mut self, number: u32, change: Change, now: Instant) -> Option<FromGuest> {
        let sight = &mut self.sight;
        if number <= sight.change {
            return None;
        }
        let is_next = number == sight.change + 1 && sight.asked.is_none();
        if change == Change::Blank {
            (sight.board, sight.asked) = (Some(Board::default()), None);
        } else if !(is_next && sight.board.as_mut().is_some_and(|it| it.take(change))) {
            let rests = |at| now.saturating_duration_since(at) < AGAIN;
            if sight.asked.is_some_and(rests) {
                return None;
            }
            sight.asked = Some(now);
            return Some(FromGuest::AskForDrawings);
        }
        sight.change = number;
        None
    }

    /// A new connection begins with everything, and the hand begins again as well.
    pub(super) fn look_again(&mut self) {
        self.sight.asked = None;
        self.sight.later.clear();
    }

    /// Whether their hand can do something on the slide.
    #[must_use]
    pub fn can_touch(&self) -> bool {
        self.has_control() && self.board().is_some()
    }
}

impl Guest {
    /// The hand does something. It is sent with the next [`Self::touches`], together with what
    /// else happens until then.
    pub fn touch(&mut self, touch: Touch) {
        let Some(seat) = self.0.seat().filter(|it| it.can_touch()) else {
            return;
        };
        let Some(seen) = seat.state().map(|it| it.shown().number) else {
            return;
        };
        let later = &mut seat.sight.later;
        if let Some((before, last)) = later.last_mut()
            && *before == seen
        {
            let is_in = match (last, &touch) {
                // Where the laser was on the way is of no use any more.
                (last @ Touch::Point(_), Touch::Point(_)) => {
                    *last = touch.clone();
                    true
                }
                (
                    Touch::Pull { to, even },
                    Touch::Pull {
                        to: more,
                        even: now,
                    },
                ) => even == now && to.go_on(more),
                _ => false,
            };
            if is_in {
                return;
            }
        }
        later.push((seen, touch));
    }

    /// What the hand has done since the last time, to be sent. Nothing of it is sent again if
    /// it gets lost: the guest sees on the slide what has arrived.
    pub fn touches(&mut self) -> Vec<FromGuest> {
        let Some(seat) = self.0.seat() else {
            return Vec::new();
        };
        let sight = &mut seat.sight;
        let later = std::mem::take(&mut sight.later).into_iter();
        let touches = later.map(|(seen, touch)| {
            sight.touch += 1;
            FromGuest::Touch {
                number: sight.touch,
                seen,
                touch,
            }
        });
        touches.collect()
    }
}

#[cfg(test)]
mod tests {
    use onyx_talk::{Mark, Path, Place, Tint};

    use super::super::tests::{inside, seat, state};
    use super::*;

    fn dot() -> Change {
        Change::Marks {
            slide: 11,
            at: 0,
            gone: 0,
            marks: vec![Mark::Stroke {
                points: vec![Place(1, 1)],
                tint: Tint::Red,
                width: 300,
            }],
        }
    }

    fn pull(x: i32) -> Touch {
        Touch::Pull {
            to: Path::to(Place(x, 0)),
            even: false,
        }
    }

    #[test]
    fn who_misses_a_change_asks_for_all() {
        let now = Instant::now();
        let mut guest = inside(now);
        let drawn = |number, change| onyx_talk::FromHost::Drawn { number, change };
        assert_eq!(guest.hear(drawn(1, Change::Blank), now), None);
        assert_eq!(guest.hear(drawn(2, dot()), now), None);
        // The third one was lost, and the fourth says nothing without it.
        let ask = Some(FromGuest::AskForDrawings);
        assert_eq!(guest.hear(drawn(4, dot()), now), ask);
        assert_eq!(guest.hear(drawn(5, dot()), now), None, "asked already");
        assert_eq!(guest.hear(drawn(3, dot()), now), None, "nor is it taken");
        assert_eq!(seat(&guest).board().unwrap().on(11).len(), 1);
        guest.hear(drawn(6, Change::Blank), now);
        guest.hear(drawn(7, dot()), now);
        guest.hear(drawn(8, dot()), now);
        assert_eq!(seat(&guest).board().unwrap().on(11).len(), 2);
    }

    #[test]
    fn a_hand_is_sent_in_few_messages() {
        let now = Instant::now();
        let mut guest = inside(now);
        guest.touch(Touch::Undo);
        assert_eq!(guest.touches(), [], "an older host would not understand it");
        guest.hear(
            onyx_talk::FromHost::Drawn {
                number: 1,
                change: Change::Blank,
            },
            now,
        );
        for x in 0..70 {
            guest.touch(pull(x));
        }
        guest.touch(Touch::Lift);
        guest.touch(Touch::Undo);
        guest.touch(Touch::Undo);
        let numbers: Vec<_> = guest
            .touches()
            .iter()
            .map(|it| {
                let FromGuest::Touch { number, seen, .. } = it else {
                    unreachable!("{it:?}");
                };
                (*number, *seen)
            })
            .collect();
        assert_eq!(numbers, [(1, 11), (2, 11), (3, 11), (4, 11), (5, 11)]);
        assert_eq!(guest.touches(), []);
        // Without control, the hand is only a pointer.
        guest.hear(state(2, 11, None), now);
        guest.touch(Touch::Undo);
        assert_eq!(guest.touches(), []);
    }
}
