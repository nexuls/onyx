//! The words for the [`Wording`](onyx_core::Wording) in a settings file. They stand here
//! because the core knows no files, and only one of the two crates may say how it is done.

use onyx_core::{Clock, DateStyle, Units};

crate::words!(DateStyle {
    DateStyle::InWords => "words",
    DateStyle::Short => "short",
    DateStyle::Iso => "iso",
});

crate::words!(Clock {
    Clock::Whole => "24",
    Clock::Halves => "12",
});

crate::words!(Units {
    Units::Decimal => "decimal",
    Units::Binary => "binary",
});
