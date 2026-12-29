//! What guests say, and which of their acts are done.

use std::time::Instant;

use onyx_talk::{Act, Deed, FromGuest, FromHost, GuestId, Outcome};

use super::{Doing, Host, Order, Phase, target};
use crate::room::{Line, News};

impl Host {
    /// A guest has said something.
    pub fn hear(&mut self, line: Line, message: FromGuest, now: Instant) -> Vec<Order> {
        let news = match message {
            FromGuest::Join { version, name } => News {
                posts: self.room.join(line, version, &name, &self.name),
                is_changed: false,
            },
            FromGuest::Return { version, pass } => self.room.come_back(line, version, pass),
            FromGuest::Leave => self.room.leave(line),
            FromGuest::AskForControl => return self.ask(line, now),
            FromGuest::Act(act) => return self.act(line, act),
            FromGuest::Touch {
                number,
                seen,
                touch,
            } => return self.touch(line, (number, seen), touch),
            FromGuest::AskForDrawings => return self.draw_again(line, now),
            FromGuest::Signal { words } => return self.signal(line, &words, now),
        };
        self.follow(news, now)
    }

    fn ask(&mut self, line: Line, now: Instant) -> Vec<Order> {
        let control = self.control;
        let person = self.room.guest_on(line);
        match person.filter(|it| !it.asks() && Some(it.id()) != control) {
            Some(person) => {
                person.own.asks = true;
                self.tell_all(now)
            }
            None => Vec::new(),
        }
    }

    fn act(&mut self, line: Line, act: Act) -> Vec<Order> {
        let Some(person) = self.room.guest_on(line) else {
            return Vec::new();
        };
        let (id, name) = (person.id(), person.name().clone());
        let (last, outcome) = person.own.act;
        if act.number <= last {
            // It was sent again because the answer was lost, or is still being done.
            let again = outcome.filter(|_| act.number == last);
            return again.map_or_else(Vec::new, |it| self.answer(id, last, it));
        }
        person.own.act = (act.number, None);
        let is_seen = matches!(self.phase, Phase::Still) && act.seen == self.shown.number;
        let refused = if self.control != Some(id) {
            Outcome::NotYours
        } else if !is_seen {
            Outcome::Late
        } else if let Some(view) = target(self.shown.view, act.action) {
            let deed = Deed {
                who: name,
                action: act.action,
            };
            self.phase = Phase::Moving(Some(Doing { who: id, act, deed }));
            return vec![Order::Show(view)];
        } else {
            Outcome::NoSuchSlide
        };
        self.answer(id, act.number, refused)
    }

    /// Says what became of an act, and remembers it for when it is sent again.
    pub(super) fn answer(&mut self, who: GuestId, number: u32, outcome: Outcome) -> Vec<Order> {
        let Some(person) = self.room.guest(who) else {
            return Vec::new();
        };
        if person.own.act.0 == number {
            person.own.act.1 = Some(outcome);
        }
        let line = person.line().into_iter();
        let words = FromHost::Answer { number, outcome };
        line.map(|line| Order::Tell(line, words.clone())).collect()
    }
}
