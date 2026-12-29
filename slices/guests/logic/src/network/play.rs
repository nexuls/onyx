//! What the speaker and the guests do, by chance.

use onyx_talk::{FromGuest, Pass, Scene, Touch, View};

use super::world::{Packet, World};
use super::{COUNT, state};
use crate::{Person, Stage};

impl World {
    /// What the speaker does.
    pub(super) fn host_acts(&mut self) {
        let now = self.now;
        let waiting = self.host.people().iter().find(|it| !it.is_in());
        if let Some(id) = waiting.map(Person::id)
            && self.dice.once_in(10)
        {
            let pass = Pass::new(std::array::from_fn(|_| {
                u8::try_from(self.dice.below(256)).unwrap()
            }));
            let orders = self.host.admit(id, pass, now);
            self.obey(orders);
        }
        if self.dice.once_in(20) {
            let count = self.host.people().len();
            let one = usize::try_from(self.dice.below(4)).unwrap();
            let to = (one < count).then(|| self.host.people()[one].id());
            let orders = self.host.hand_control(to, now);
            self.obey(orders);
        }
        if self.dice.once_in(25) {
            let slide = u32::try_from(self.dice.below(COUNT.into())).unwrap();
            self.go(View::new(1, slide, COUNT, Scene::Slide).unwrap());
        }
        if self.dice.once_in(15) {
            let slide = u32::try_from(self.dice.below(COUNT.into())).unwrap();
            self.draw(slide);
        }
        if self.is_bad && self.dice.once_in(600) {
            let first = self.host.people().first().map(Person::id);
            let orders = first.map(|id| self.host.remove(id, now));
            self.obey(orders.unwrap_or_default());
        }
    }

    pub(super) fn guest_acts(&mut self, number: usize) {
        let (now, action) = (self.now, self.dice.action());
        let wants = self.is_bad && self.dice.once_in(4);
        let breaks = self.is_bad && self.dice.once_in(150);
        let connects = self.dice.once_in(10);
        let draws = self.is_bad && self.dice.once_in(4);
        let seat = &mut self.seats[number];
        let Some(line) = seat.line else {
            if connects && let Some(hello) = seat.guest.connected(now) {
                let line = self.line();
                self.seats[number].line = Some(line);
                self.send(Packet::ToHost(line, hello.write()));
            }
            return;
        };
        let seen = state(&seat.guest).map(|it| it.shown().view);
        let act = wants.then(|| seat.guest.press(action, now)).flatten();
        if let Some(FromGuest::Act(act)) = &act {
            let Stage::In(place) = seat.guest.stage() else {
                unreachable!("only from inside");
            };
            let key = (place.you(), act.number);
            assert_eq!(self.pressed.insert(key, (seen.unwrap(), action)), None);
        }
        let again = seat.guest.tick(now);
        if draws {
            seat.guest.touch(Touch::Undo);
        }
        let touches = seat.guest.touches();
        for message in act.into_iter().chain(again).chain(touches) {
            self.send(Packet::ToHost(line, message.write()));
        }
        if breaks {
            self.cut(line);
            // The host may notice later than the guest comes back.
            if self.dice.once_in(2) {
                let orders = self.host.lost(line, now);
                self.obey(orders);
            }
        }
    }
}
