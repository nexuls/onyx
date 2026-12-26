//! [`Grid`]: the switches for the permissions of many files at once.

use onyx_core::{PermissionBit, Permissions, PermissionsEdit, PermissionsError, Right, Who};

/// How a switch stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// All of them have it, or will have it.
    On,
    /// None of them has it, or will have it.
    Off,
    /// Some have it, or nobody knows, and that stays so.
    Left,
}

impl Mark {
    const fn wanted(self) -> Option<bool> {
        match self {
            Self::On => Some(true),
            Self::Off => Some(false),
            Self::Left => None,
        }
    }
}

const SPECIAL: [PermissionBit; 3] = [
    PermissionBit::RunAsOwner,
    PermissionBit::RunAsGroup,
    PermissionBit::KeepNames,
];

/// Every switch there is.
fn every_bit() -> impl Iterator<Item = PermissionBit> {
    let rights = |who| Right::ALL.map(|right| PermissionBit::Allow(who, right));
    Who::ALL.into_iter().flat_map(rights).chain(SPECIAL)
}

/// What files may be used for now, and what shall become of that.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grid {
    /// What they have. Empty if nobody has looked at them.
    now: Vec<Permissions>,
    edit: PermissionsEdit,
}

impl Grid {
    /// For files that were looked at. Without any, every switch stands at
    /// [`Mark::Left`].
    #[must_use]
    pub fn new(now: Vec<Permissions>) -> Self {
        let edit = PermissionsEdit::default();
        Self { now, edit }
    }

    /// How a switch stands, with what was changed.
    #[must_use]
    pub fn mark(&self, bit: PermissionBit) -> Mark {
        match self.edit.wanted(bit) {
            Some(true) => Mark::On,
            Some(false) => Mark::Off,
            None => self.before(bit),
        }
    }

    /// How it stood at first.
    fn before(&self, bit: PermissionBit) -> Mark {
        let with = self.now.iter().filter(|now| now.has(bit)).count();
        match with {
            _ if self.now.is_empty() => Mark::Left,
            0 => Mark::Off,
            with if with == self.now.len() => Mark::On,
            _ => Mark::Left,
        }
    }

    /// Moves a switch on. One that was left alone at first comes back to that.
    pub fn press(&mut self, bit: PermissionBit) {
        let next = match self.mark(bit) {
            Mark::On => Mark::Off,
            Mark::Off if self.before(bit) == Mark::Left => Mark::Left,
            Mark::Off | Mark::Left => Mark::On,
        };
        self.put(bit, next);
    }

    /// Only a difference counts as a change.
    fn put(&mut self, bit: PermissionBit, mark: Mark) {
        let wanted = mark.wanted().filter(|_| mark != self.before(bit));
        self.edit = self.edit.with(bit, wanted);
    }

    /// The number for all of it, as people write it. `None` if any switch is left.
    #[must_use]
    pub fn octal(&self) -> Option<String> {
        let mut all = PermissionsEdit::default();
        for bit in every_bit() {
            all = all.with(bit, Some(self.mark(bit).wanted()?));
        }
        Some(all.apply(Permissions::from_mode(0)).octal())
    }

    /// Sets every switch as such a number says.
    ///
    /// # Errors
    ///
    /// Fails for a text that is no such number, or not yet. Nothing changes then.
    pub fn write_octal(&mut self, text: &str) -> Result<(), PermissionsError> {
        let wanted = Permissions::parse_octal(text)?;
        for bit in every_bit() {
            let mark = if wanted.has(bit) { Mark::On } else { Mark::Off };
            self.put(bit, mark);
        }
        Ok(())
    }

    /// What was changed.
    #[must_use]
    pub const fn edit(&self) -> PermissionsEdit {
        self.edit
    }

    /// Whether this would take a right away from somebody who has it, or may have it.
    pub(crate) fn takes(&self, bit: PermissionBit) -> bool {
        self.edit.wanted(bit) == Some(false)
    }

    /// Whether this would give a right to somebody who may not have it now.
    pub(crate) fn gives(&self, bit: PermissionBit) -> bool {
        self.edit.wanted(bit) == Some(true)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const READ: PermissionBit = PermissionBit::Allow(Who::Others, Right::Read);

    fn grid(modes: &[u32]) -> Grid {
        Grid::new(modes.iter().copied().map(Permissions::from_mode).collect())
    }

    #[test]
    fn a_switch_goes_around() {
        let mut same = grid(&[0o644, 0o744]);
        assert_eq!(same.mark(READ), Mark::On);
        same.press(READ);
        assert_eq!(
            (same.mark(READ), same.edit().wanted(READ)),
            (Mark::Off, Some(false))
        );
        // Back where it was, so there is nothing to change.
        same.press(READ);
        assert!(same.edit().is_nothing());

        let mut mixed = grid(&[0o644, 0o640]);
        let mut seen = Vec::new();
        for _ in 0..4 {
            seen.push(mixed.mark(READ));
            mixed.press(READ);
        }
        assert_eq!(seen, [Mark::Left, Mark::On, Mark::Off, Mark::Left]);
    }

    #[test]
    fn a_number_is_there_when_all_is_decided() {
        assert_eq!(grid(&[0o644, 0o644]).octal().as_deref(), Some("644"));
        assert_eq!(grid(&[0o644, 0o640]).octal(), None);
        let mut unknown = grid(&[]);
        assert_eq!((unknown.octal(), unknown.mark(READ)), (None, Mark::Left));
        unknown.write_octal("2755").unwrap();
        assert_eq!(unknown.octal().as_deref(), Some("2755"));
        assert!(unknown.write_octal("9").is_err());
        assert_eq!(unknown.octal().as_deref(), Some("2755"));
    }

    proptest! {
        #[test]
        fn a_number_gives_every_file_exactly_that(
            now in proptest::collection::vec(0..=0o7777_u32, 0..4),
            new in 0..=0o7777_u32,
        ) {
            let mut grid = grid(&now);
            let new = Permissions::from_mode(new);
            grid.write_octal(&new.octal()).unwrap();
            for old in now {
                prop_assert_eq!(grid.edit().apply(Permissions::from_mode(old)), new);
            }
        }
    }
}
