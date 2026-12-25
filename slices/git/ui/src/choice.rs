//! [`Choice`]: how the user chose something in a list.

use gpui_kit::ClickEvent;

/// How something in a list was chosen. Who hears of it decides what follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The keys went there, maybe only on their way.
    Moved,
    /// It was clicked.
    Pressed,
    /// It was clicked twice, or opened with the keys.
    Opened,
}

impl Choice {
    /// The second click comes after a first one that was told already.
    pub(crate) fn of(click: &ClickEvent) -> Self {
        if click.click_count() == 2 {
            Self::Opened
        } else {
            Self::Pressed
        }
    }
}
