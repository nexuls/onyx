//! Four guests who say anything at any time. Nobody gets more than the speaker gave them.

use onyx_talk::Touch;
use proptest::prelude::*;

use super::*;
use crate::anything::words;

#[derive(Clone, Debug)]
enum Step {
    Says(u64, FromGuest),
    Admit(u32),
    Give(Option<u32>),
    Shown(u32),
    Lost(u64),
    Later(u64),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        8 => (1..5_u64, words()).prop_map(|(line, words)| Step::Says(line, words)),
        1 => (1..6_u32).prop_map(Step::Admit),
        1 => proptest::option::of(1..6_u32).prop_map(Step::Give),
        1 => (0..44_u32).prop_map(Step::Shown),
        1 => (1..5_u64).prop_map(Step::Lost),
        1 => (0..700_u64).prop_map(Step::Later),
    ]
}

impl Room {
    fn does(&mut self, step: Step) -> Vec<Order> {
        match step {
            Step::Says(line, words) => self.hear(line, words),
            Step::Admit(id) => self.host.admit(GuestId(id), pass(id), self.now),
            Step::Give(to) => self.host.hand_control(to.map(GuestId), self.now),
            Step::Shown(slide) => self.shown(slide),
            Step::Lost(line) => self.host.lost(Line(line), self.now),
            Step::Later(seconds) => self.later(seconds),
        }
    }

    fn line_with_control(&self) -> Option<Line> {
        let id = self.host.control()?;
        let holds = |it: &&Person| it.id() == id;
        self.host.people().iter().find(holds)?.line()
    }
}

proptest! {
    #[test]
    fn nobody_does_more_than_they_may(steps in proptest::collection::vec(step(), 1..80)) {
        let mut room = Room::full();
        for step in steps {
            let holder = room.line_with_control();
            let from = if let Step::Says(line, _) = &step {
                Some(Line(*line))
            } else {
                None
            };
            let orders = room.does(step);
            let inside: Vec<_> = room.host.people().iter().filter(|it| it.is_in()).collect();
            prop_assert!(inside.len() <= 20);
            if let Some(id) = room.host.control() {
                prop_assert!(inside.iter().any(|it| it.id() == id), "control is with nobody");
            }
            for order in orders {
                match order {
                    Order::Show(view) => {
                        prop_assert!(from.is_some() && from == holder);
                        prop_assert!(view.slide() < 44);
                    }
                    Order::Touch(touch) => {
                        prop_assert!(from.is_some() && from == holder, "{touch:?}");
                        prop_assert_ne!(touch, Touch::Undo, "nobody has sent it");
                    }
                    // Only those who are in hear anything of the talk.
                    Order::Tell(line, FromHost::State(_) | FromHost::Drawn { .. }) => {
                        prop_assert!(inside.iter().any(|it| it.line() == Some(line)));
                    }
                    Order::Tell(..) | Order::Close(_) | Order::Rest => {}
                }
            }
        }
    }
}
