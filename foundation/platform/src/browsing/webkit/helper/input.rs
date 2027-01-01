//! Turns what the user does into events of the platform.

use std::ffi::{c_int, c_uint};
use std::ptr;

use super::desk::{Desk, Tab};
use super::ffi as c;
use crate::browsing::orders::{Button, Held, Key};

// Kinds of events, and what they come from.
const DOWN: c_int = 1;
const UP: c_int = 2;
const MOVE: c_int = 3;
const KEY_DOWN: c_int = 7;
const KEY_UP: c_int = 8;
const MOUSE: c_int = 0;
const KEYBOARD: c_int = 2;
const TOUCHPAD: c_int = 4;

/// WebKit makes the steps of a touchpad that much longer.
const LONGER: f64 = 2.5;

fn bits(held: Held) -> c_uint {
    c_uint::from(held.control)
        | c_uint::from(held.shift) << 1
        | c_uint::from(held.alt) << 2
        | c_uint::from(held.meta) << 3
}

fn now() -> u32 {
    // SAFETY: only reads the clock.
    let thousandths = unsafe { c::g_get_monotonic_time() } / 1000;
    // Starts again after 49 days, as the library expects.
    u32::try_from(thousandths & i64::from(u32::MAX)).unwrap_or_default()
}

impl Tab {
    /// Hands an event over.
    ///
    /// # Safety
    ///
    /// `event` is a new event for this view.
    unsafe fn pass(&self, event: c::Ptr) {
        // SAFETY: the view lives as long as the tab. The event was ours, and is let go.
        unsafe {
            c::wpe_view_event(self.view, event);
            c::wpe_event_unref(event);
        }
    }

    pub(super) fn move_to(&self, at: (f64, f64), held: Held) {
        let before = self.pointer.replace(at);
        if before == at {
            return;
        }
        let held = bits(held) | self.buttons.get();
        let by = (at.0 - before.0, at.1 - before.1);
        // SAFETY: the view lives, and the event is passed on once.
        unsafe {
            self.pass(c::wpe_event_pointer_move_new(
                MOVE,
                self.view,
                MOUSE,
                now(),
                held,
                at.0,
                at.1,
                by.0,
                by.1,
            ));
        }
    }

    pub(super) fn press(&self, button: Button, down: bool, at: (f64, f64), held: Held) {
        self.move_to(at, held);
        let (number, bit) = match button {
            Button::Left => (1, 1 << 8),
            Button::Middle => (2, 1 << 9),
            Button::Right => (3, 1 << 10),
        };
        let time = now();
        let (kind, was) = (if down { DOWN } else { UP }, self.buttons.get());
        self.buttons.set(if down { was | bit } else { was & !bit });
        let with = bits(held) | (self.buttons.get() & !bit);
        // SAFETY: the view lives, and the event is passed on once.
        unsafe {
            let count = if down {
                c::wpe_view_compute_press_count(self.view, at.0, at.1, number, time)
            } else {
                0
            };
            self.pass(c::wpe_event_pointer_button_new(
                kind, self.view, MOUSE, time, with, number, at.0, at.1, count,
            ));
        }
    }

    pub(super) fn scroll(&self, by: (f64, f64), at: (f64, f64), held: Held) {
        self.move_to(at, held);
        let by = (by.0 / LONGER, by.1 / LONGER);
        // SAFETY: the view lives, and the event is passed on once.
        unsafe {
            self.pass(c::wpe_event_scroll_new(
                self.view,
                TOUCHPAD,
                now(),
                bits(held),
                by.0,
                by.1,
                1,
                0,
                at.0,
                at.1,
            ));
        }
    }

    pub(super) fn key(&self, key: &Key, down: bool, held: Held) {
        let Some(value) = value_of(key) else {
            return;
        };
        let kind = if down { KEY_DOWN } else { KEY_UP };
        let (mut found, mut count) = (ptr::null_mut(), 0);
        // SAFETY: the library fills both, and what it gives is ours to free.
        let code = unsafe {
            let map = Desk::with(|desk| c::wpe_display_get_keymap(desk.display));
            let map = map.unwrap_or(ptr::null_mut());
            let any = !map.is_null()
                && c::wpe_keymap_get_entries_for_keyval(map, value, &raw mut found, &raw mut count)
                    != 0;
            let code = if any && count > 0 {
                (*found).keycode
            } else {
                0
            };
            c::g_free(found.cast());
            code
        };
        // SAFETY: the view lives, and the event is passed on once.
        unsafe {
            self.pass(c::wpe_event_keyboard_new(
                kind,
                self.view,
                KEYBOARD,
                now(),
                bits(held),
                code,
                value,
            ));
        }
    }
}

/// The number of a key in the lists of X11, which the platform uses.
fn value_of(key: &Key) -> Option<c_uint> {
    let name = match key {
        // The first 256 letters have their own numbers there.
        Key::Writes(letter) => {
            let letter = u32::from(*letter);
            return Some(if letter < 0x100 {
                letter
            } else {
                0x0100_0000 + letter
            });
        }
        Key::Named(name) => name.as_str(),
    };
    Some(match name {
        "Backspace" => 0xff08,
        "Tab" => 0xff09,
        "Enter" => 0xff0d,
        "Escape" => 0xff1b,
        "Home" => 0xff50,
        "ArrowLeft" => 0xff51,
        "ArrowUp" => 0xff52,
        "ArrowRight" => 0xff53,
        "ArrowDown" => 0xff54,
        "PageUp" => 0xff55,
        "PageDown" => 0xff56,
        "End" => 0xff57,
        "Insert" => 0xff63,
        "Delete" => 0xffff,
        "Shift" => 0xffe1,
        "Control" => 0xffe3,
        "Alt" => 0xffe9,
        "Meta" => 0xffeb,
        _ => {
            let number: c_uint = name.strip_prefix('F')?.parse().ok()?;
            return (1..=24).contains(&number).then(|| 0xffbd + number);
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_the_numbers_of_x11() {
        for (key, number) in [
            (Key::Writes('a'), Some(0x61)),
            (Key::Writes('é'), Some(0xe9)),
            (Key::Writes('€'), Some(0x0100_20ac)),
            (Key::Named("F12".into()), Some(0xffc9)),
            (Key::Named("ArrowDown".into()), Some(0xff54)),
            (Key::Named("F99".into()), None),
            (Key::Named("Nothing".into()), None),
        ] {
            assert_eq!(value_of(&key), number, "{key:?}");
        }
    }
}
