//! [`Dice`]: what happens by chance, and again in the same way for the same seed.

use onyx_talk::Action;

use super::COUNT;

/// Numbers that look random, and are the same for the same seed.
pub(super) struct Dice(pub(super) u64);

impl Dice {
    pub(super) fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % end
    }

    /// Once in so many times.
    pub(super) fn once_in(&mut self, times: u64) -> bool {
        self.below(times) == 0
    }

    pub(super) fn action(&mut self) -> Action {
        let to = u32::try_from(self.below(COUNT.into())).unwrap();
        let all = [
            Action::Next,
            Action::Next,
            Action::Back,
            Action::Last,
            Action::GoTo(to),
            Action::Black,
            Action::Slide,
        ];
        all[usize::try_from(self.below(7)).unwrap()]
    }
}
