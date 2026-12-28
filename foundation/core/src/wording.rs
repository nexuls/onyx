//! [`Wording`]: how dates, times and sizes are written, the same everywhere in Onyx.
//!
//! A size is printed in many places that know nothing of settings. So the choice is one
//! value for the whole process, which the app sets at the start and after each change.

use std::sync::atomic::{AtomicU8, Ordering};

/// How the date of a file is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateStyle {
    /// "Today, 14:05" and "27 Feb 2026".
    #[default]
    InWords,
    /// "27 Feb 2026, 14:05".
    Short,
    /// "2026-02-27 14:05".
    Iso,
}

/// How hours are counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Clock {
    /// 14:05.
    #[default]
    Whole,
    /// 2:05 PM.
    Halves,
}

/// What a kilobyte is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Units {
    /// 1000 bytes, as drives are labelled.
    #[default]
    Decimal,
    /// 1024 bytes, written KiB.
    Binary,
}

/// All of it together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wording {
    /// How dates are written.
    pub dates: DateStyle,
    /// How times are written.
    pub clock: Clock,
    /// How sizes are written.
    pub units: Units,
}

/// The style of dates in the lowest two bits, then one bit for each of the others.
static IN_USE: AtomicU8 = AtomicU8::new(0);

impl Wording {
    /// The one in use.
    #[must_use]
    pub fn in_use() -> Self {
        let bits = IN_USE.load(Ordering::Relaxed);
        Self {
            dates: match bits & 0b11 {
                1 => DateStyle::Short,
                2 => DateStyle::Iso,
                _ => DateStyle::InWords,
            },
            clock: if bits & 0b100 == 0 {
                Clock::Whole
            } else {
                Clock::Halves
            },
            units: if bits & 0b1000 == 0 {
                Units::Decimal
            } else {
                Units::Binary
            },
        }
    }

    /// Uses this one from now on. What is on screen has to be drawn again.
    pub fn use_now(self) {
        let dates = match self.dates {
            DateStyle::InWords => 0,
            DateStyle::Short => 1,
            DateStyle::Iso => 2,
        };
        let clock = match self.clock {
            Clock::Whole => 0,
            Clock::Halves => 0b100,
        };
        let units = match self.units {
            Units::Decimal => 0,
            Units::Binary => 0b1000,
        };
        IN_USE.store(dates | clock | units, Ordering::Relaxed);
    }
}
