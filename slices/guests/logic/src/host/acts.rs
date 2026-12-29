//! What guests say, and which of their acts are done.

use std::time::Instant;

use onyx_talk::{Act, Deed, FromGuest, FromHost, GuestId, Outcome};

use super::{Doing, Host, Line, Order, Phase, target};

impl Host {
    /// A guest has said something.
    pub fn hear(&mut self, line: Line, message: FromGuest, now: Instant) -> Vec<Order> {
        let (version, name) = match message {
            FromGuest::Join { version, name } => (version, name),
            FromGuest::Return { version, pass } => {
                return self.come_back(line, version, pass, now);
            }
            FromGuest::AskForControl => return self.ask(line, now),
            FromGuest::Act(act) => return self.act(line, act),
            FromGuest::Leave => {
                let person = self.people.on(line).map(|person| person.id);
                let mut orders = vec![Order::Close(line)];
                orders.extend(person.into_iter().flat_map(|id| self.forget(id, now)));
                return orders;
            }
        };
        self.join(line, version, &name)
    }

    fn ask(&mut self, line: Line, now: Instant) -> Vec<Order> {
        let control = self.control;
        let person = self.people.on(line).filter(|it| it.is_in());
        match person.filter(|it| !it.asks && Some(it.id) != control) {
            Some(person) => {
                person.asks = true;
                self.tell_all(now)
            }
            None => Vec::new(),
        }
    }

    fn act(&mut self, line: Line, act: Act) -> Vec<Order> {
        let Some(person) = self.people.on(line).filter(|it| it.is_in()) else {
            return Vec::new();
        };
        let (id, name) = (person.id, person.name.clone());
        let (last, outcome) = person.act;
        if act.number <= last {
            // It was sent again because the answer was lost, or is still being done.
            let again = outcome.filter(|_| act.number == last);
            return again.map_or_else(Vec::new, |it| self.answer(id, last, it));
        }
        person.act = (act.number, None);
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
        let Some(person) = self.people.get_mut(who) else {
            return Vec::new();
        };
        if person.act.0 == number {
            person.act.1 = Some(outcome);
        }
        let line = person.line().into_iter();
        let words = FromHost::Answer { number, outcome };
        line.map(|line| Order::Tell(line, words.clone())).collect()
    }
}
