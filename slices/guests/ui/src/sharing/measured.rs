//! How good the connections to the guests are, as the network has measured them.

use std::cmp::Reverse;

use gpui_kit::Context;
use onyx_guests::{Person, Quality};

use super::Sharing;

impl Sharing {
    /// `None` if they are not connected, or nothing was measured yet.
    pub(crate) fn quality(&self, person: &Person) -> Option<Quality> {
        let shared = self.shared.as_ref()?;
        shared.measured.get(&person.line()?).copied()
    }

    /// The guest whose connection matters most: the one with control, and otherwise the one
    /// with the worst.
    pub(crate) fn weakest(&self) -> Option<(&Person, Option<Quality>)> {
        let host = self.host()?;
        let mut guests = host.people().iter().filter(|it| it.is_in());
        if let Some(holder) = host.control() {
            let holder = guests.find(|it| it.id() == holder)?;
            return Some((holder, self.quality(holder)));
        }
        let measured = guests.filter_map(|it| Some((it, self.quality(it)?)));
        // Of equals the first, so that it does not change all the time.
        let worst = measured.min_by_key(|(_, it)| Reverse((it.grade(), it.latency)));
        worst.map(|(person, quality)| (person, Some(quality)))
    }

    /// Whether all numbers are shown below the guests.
    pub(crate) const fn shows_connections(&self) -> bool {
        self.shows_connections
    }

    pub(crate) fn show_connections(&mut self, shows: bool, cx: &mut Context<Self>) {
        self.shows_connections = shows;
        cx.notify();
    }

    /// Goes from anywhere to the numbers, and from there back to the notes.
    pub(crate) fn toggle_connections(&mut self, cx: &mut Context<Self>) {
        let shows = !(self.is_open && self.shows_connections);
        (self.is_open, self.shows_connections) = (shows, shows);
        cx.notify();
    }
}
