//! What guests tell the speaker with one press (TLK-08), and how long that is seen.

use std::time::{Duration, Instant};

use onyx_talk::{GuestId, Sent, SignalWords, Signals};

use super::{Host, Order};
use crate::room::Line;

/// So long everybody sees it.
const SHOWN: Duration = Duration::from_secs(6);
/// A guest can send the next one after that.
const REST: Duration = Duration::from_secs(3);

/// The buttons of the guests, and what they have pressed.
#[derive(Debug, Default)]
pub(super) struct Signalling {
    pub(super) buttons: Signals,
    /// At most one of each guest. The newest is the last.
    now: Vec<(GuestId, Instant, Sent)>,
}

impl Signalling {
    pub(super) fn sent(&self) -> impl ExactSizeIterator<Item = &Sent> {
        self.now.iter().map(|(_, _, sent)| sent)
    }

    /// Whether anything was seen for long enough, and is gone now.
    pub(super) fn tick(&mut self, now: Instant) -> bool {
        let before = self.now.len();
        self.now
            .retain(|(_, at, _)| now.saturating_duration_since(*at) < SHOWN);
        self.now.len() != before
    }
}

impl Host {
    /// Gives guests these buttons, instead of those that they had.
    pub fn set_signals(&mut self, buttons: Signals, now: Instant) -> Vec<Order> {
        if self.signalling.buttons == buttons {
            return Vec::new();
        }
        self.signalling.buttons = buttons;
        self.tell_all(now)
    }

    /// What guests have told a moment ago, the newest last. Only the speaker and the guests
    /// may see it, never the audience.
    pub fn sent(&self) -> impl ExactSizeIterator<Item = &Sent> {
        self.signalling.sent()
    }

    /// A guest has pressed the button with these words. What it looks like is up to us.
    pub(super) fn signal(&mut self, line: Line, words: &SignalWords, now: Instant) -> Vec<Order> {
        let Some(person) = self.room.guest_on(line) else {
            return Vec::new();
        };
        let rests = |at| now.saturating_duration_since(at) < REST;
        let Some(signal) = self.signalling.buttons.find(words).cloned() else {
            return Vec::new();
        };
        if person.own.signalled.is_some_and(rests) {
            return Vec::new();
        }
        person.own.signalled = Some(now);
        let (id, who) = (person.id(), person.name().clone());
        self.signalling.now.retain(|(it, ..)| *it != id);
        self.signalling.now.push((id, now, Sent { who, signal }));
        self.tell_all(now)
    }
}

#[cfg(test)]
mod tests {
    use onyx_talk::{FromGuest, FromHost, GuestName, Pass, Scene, VERSION, View};

    use super::*;
    use crate::OwnSignals;

    struct Room {
        host: Host,
        now: Instant,
    }

    impl Room {
        /// With Asha on the line 1 and Ben on the line 2, who were let in, and Mira at the door.
        fn new() -> Self {
            let now = Instant::now();
            let view = View::new(1, 0, 9, Scene::Slide).unwrap();
            let mut host = Host::new(view, crate::HostName::default().into(), now);
            host.set_signals(OwnSignals::default().into(), now);
            for (number, name) in [(1, "Asha"), (2, "Ben"), (3, "Mira")] {
                let name = GuestName::parse(name).unwrap();
                let version = VERSION;
                host.hear(Line(number), FromGuest::Join { version, name }, now);
            }
            for number in [1, 2] {
                host.admit(GuestId(number.into()), Pass::new([number; 16]), now);
            }
            Self { host, now }
        }

        fn press(&mut self, line: u64, words: &str) -> Vec<Order> {
            let words = SignalWords::parse(words).unwrap();
            let message = FromGuest::Signal { words };
            self.host.hear(Line(line), message, self.now)
        }

        fn later(&mut self, seconds: u64) -> Vec<Order> {
            self.now += Duration::from_secs(seconds);
            self.host.tick(self.now)
        }

        fn seen(&self) -> Vec<String> {
            let sent = self.host.sent();
            sent.map(|it| format!("{}: {}", it.who, it.signal.words))
                .collect()
        }
    }

    #[test]
    fn everybody_sees_a_signal_for_a_moment() {
        let mut room = Room::new();
        // Nobody needs control for it.
        let orders = room.press(1, "Question");
        assert_eq!(orders.len(), 2);
        let Order::Tell(Line(2), FromHost::State(state)) = &orders[1] else {
            unreachable!("{orders:?}");
        };
        assert_eq!((state.sent().len(), state.signals().len()), (1, 3));
        room.later(2);
        room.press(2, "Louder, please");
        assert_eq!(room.seen(), ["Asha: Question", "Ben: Louder, please"]);
        room.later(4);
        assert_eq!(room.seen(), ["Ben: Louder, please"]);
        // All are told that it is gone.
        assert_eq!((room.later(2).len(), room.seen().len()), (2, 0));
    }

    #[test]
    fn a_guest_signals_only_every_few_seconds() {
        let mut room = Room::new();
        room.press(1, "Question");
        assert_eq!(room.press(1, "Louder, please"), []);
        room.later(3);
        room.press(1, "Louder, please");
        assert_eq!(room.seen(), ["Asha: Louder, please"]);
    }

    #[test]
    fn nothing_but_the_buttons_of_the_speaker_is_shown() {
        let mut room = Room::new();
        assert_eq!(room.press(1, "Send me money"), []);
        // Whoever waits at the door has no buttons.
        assert_eq!(room.press(3, "Question"), []);
        let now = room.now;
        assert_eq!(room.host.set_signals(Signals::default(), now).len(), 2);
        assert_eq!(room.host.set_signals(Signals::default(), now), []);
        assert_eq!(room.press(1, "Question"), []);
        assert_eq!(room.host.sent().len(), 0);
    }
}
