//! Guests who are only pretended, for tests and pictures. Nothing leaves this computer.

use std::net::TcpListener;
use std::time::Duration;

use gpui_kit::{App, Entity};
use onyx_guests::talk::{Act, Action, FromGuest, GuestName, SignalWords, Touch, VERSION};
use onyx_guests::{Address, Heard, Line, Loss, Quality, Settings, Way};
use onyx_ui::change_settings;

use crate::Sharing;
/// The other side: a visit whose speaker is pretended.
pub use crate::visit::pretended;

/// A meeting point that takes calls and never answers, while this is kept.
pub struct Silence(#[expect(dead_code, reason = "is kept to go on")] TcpListener);

/// Has talks shared through such a meeting point.
///
/// # Panics
///
/// If the system gives us no socket.
#[must_use]
pub fn set_silent_meeting_point(cx: &mut App) -> Silence {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a socket");
    let port = listener.local_addr().expect("its address").port();
    let address = Address::parse(&format!("http://127.0.0.1:{port}")).ok();
    change_settings::<Settings>(cx, |it| it.meeting = address);
    Silence(listener)
}

fn hear(sharing: &Entity<Sharing>, heard: Heard, cx: &mut App) {
    sharing.update(cx, |it, cx| it.hear(heard, cx));
}

/// The meeting point has answered.
pub fn meet(sharing: &Entity<Sharing>, cx: &mut App) {
    hear(sharing, Heard::Met, cx);
}

/// Somebody is at the door.
///
/// # Panics
///
/// If nobody can have that name.
pub fn knock(sharing: &Entity<Sharing>, line: u64, name: &str, cx: &mut App) {
    let name = GuestName::parse(name).expect("a name");
    let words = FromGuest::Join {
        version: VERSION,
        name,
    };
    hear(sharing, Heard::Said(Line(line), words), cx);
}

/// The direct connection to a guest was measured, with so many milliseconds there and back.
pub fn measure(sharing: &Entity<Sharing>, line: u64, latency: u64, cx: &mut App) {
    let quality = Quality {
        way: Way::Direct,
        latency: Duration::from_millis(latency),
        jitter: Duration::from_millis(latency / 12),
        loss: Some(Loss {
            lost: u32::from(latency > 100),
            of: 30,
        }),
        delay: Some(Duration::from_millis(latency + 26)),
        to_guest: 1_240_000,
        from_guest: 320,
    };
    hear(sharing, Heard::Measured(Line(line), quality), cx);
}

/// The connection to a guest is gone.
pub fn lose(sharing: &Entity<Sharing>, line: u64, cx: &mut App) {
    hear(sharing, Heard::Lost(Line(line)), cx);
}

/// The speaker clicks on the connection in the status bar.
pub fn show_connections(sharing: &Entity<Sharing>, cx: &mut App) {
    sharing.update(cx, Sharing::toggle_connections);
}

/// A guest would like to have control.
pub fn ask(sharing: &Entity<Sharing>, line: u64, cx: &mut App) {
    hear(
        sharing,
        Heard::Said(Line(line), FromGuest::AskForControl),
        cx,
    );
}

/// A guest presses the button for the next slide, for the first time. What they saw is told
/// by its number, and the first one has 1.
pub fn next(sharing: &Entity<Sharing>, line: u64, seen: u32, cx: &mut App) {
    let act = Act {
        number: 1,
        seen,
        action: Action::Next,
    };
    hear(sharing, Heard::Said(Line(line), FromGuest::Act(act)), cx);
}

/// The hand of a guest does these things on the slide, one after another. `seen` is the
/// number of what they saw.
pub fn touch(sharing: &Entity<Sharing>, line: u64, seen: u32, touches: Vec<Touch>, cx: &mut App) {
    for (number, touch) in (1..).zip(touches) {
        let words = FromGuest::Touch {
            number,
            seen,
            touch,
        };
        hear(sharing, Heard::Said(Line(line), words), cx);
    }
}

/// A guest presses the button with these words.
///
/// # Panics
///
/// If no signal can say that.
pub fn signal(sharing: &Entity<Sharing>, line: u64, words: &str, cx: &mut App) {
    let words = SignalWords::parse(words).expect("short words");
    let words = FromGuest::Signal { words };
    hear(sharing, Heard::Said(Line(line), words), cx);
}

/// The speaker opens the panel, and shares the talk with that.
pub fn open_panel(sharing: &Entity<Sharing>, cx: &mut App) {
    sharing.update(cx, |it, cx| {
        it.start(cx);
        it.toggle_panel(cx);
    });
}

/// The speaker goes from the guests to the notes.
pub fn turn_to_notes(sharing: &Entity<Sharing>, cx: &mut App) {
    sharing.update(cx, |it, cx| {
        if it.is_open() {
            it.toggle_panel(cx);
        }
    });
}

/// The speaker lets a guest in, and gives them control if they are the one.
pub fn admit(sharing: &Entity<Sharing>, name: &str, has_control: bool, cx: &mut App) {
    sharing.update(cx, |it, cx| {
        let mut people = it.host().into_iter().flat_map(onyx_guests::Host::people);
        let id = people
            .find(|it| it.name().as_str() == name)
            .map(onyx_guests::Person::id);
        if let Some(id) = id {
            it.admit(id, cx);
            if has_control {
                it.hand_control(Some(id), cx);
            }
        }
    });
}
