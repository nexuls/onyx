//! A visit whose speaker is only pretended, for tests and pictures.

use std::time::Duration;

use gpui_kit::{App, Entity};
use onyx_guests::talk::{
    Change, FromHost, GuestId, GuestName, Listed, Outcome, Pass, Presence, Scene, Sent, Shown,
    TalkState, Time, View, Whole,
};
use onyx_guests::{Gone, Invitation, Loss, OwnSignals, Quality, Told, Way};

use super::Visiting;

/// Who the guest is in the list.
const YOU: GuestId = GuestId(2);

fn hear(visiting: &Entity<Visiting>, told: Told, cx: &mut App) {
    visiting.update(cx, |it, cx| it.hear(told, cx));
}

/// The speaker says this.
pub fn say(visiting: &Entity<Visiting>, words: FromHost, cx: &mut App) {
    hear(visiting, Told::Said(words), cx);
}

/// Joins a talk with any code.
///
/// # Panics
///
/// If nobody can have that name.
pub fn join(visiting: &Entity<Visiting>, name: &str, cx: &mut App) {
    let to = Invitation::parse("7K4M-Q2XP-9TRD").expect("a code");
    let name = GuestName::parse(name).expect("a name");
    visiting.update(cx, |it, cx| it.join(to, name, cx));
}

/// The speaker lets them in. They have the number 2, since somebody else was first.
pub fn admit(visiting: &Entity<Visiting>, cx: &mut App) {
    hear(visiting, Told::Connected, cx);
    let welcome = FromHost::Welcome {
        you: YOU,
        pass: Pass::new([7; 16]),
        acts: 0,
    };
    say(visiting, welcome, cx);
}

/// The talk of "Asha" with Mira and this guest, who may have control, stands there now.
///
/// # Panics
///
/// If there is no such slide.
pub fn show(visiting: &Entity<Visiting>, at: (u32, u32), has_control: bool, cx: &mut App) {
    stand(visiting, at, has_control, Vec::new(), cx);
}

/// Somebody has pressed the button with this number, and everybody sees that now.
///
/// # Panics
///
/// If the talk stands nowhere yet, or there is no such button.
pub fn signal(visiting: &Entity<Visiting>, who: &str, button: usize, cx: &mut App) {
    let state = visiting.read(cx).state().expect("a talk").clone();
    let mut sent = state.sent().to_vec();
    sent.push(Sent {
        who: GuestName::parse(who).expect("a name"),
        signal: state.signals()[button].clone(),
    });
    let view = state.shown().view;
    let has_control = state.control() == Some(YOU);
    let at = (view.slide(), view.count());
    stand(visiting, at, has_control, sent, cx);
}

fn stand(
    visiting: &Entity<Visiting>,
    (slide, count): (u32, u32),
    has_control: bool,
    sent: Vec<Sent>,
    cx: &mut App,
) {
    let name = |name: &str| GuestName::parse(name).expect("a name");
    let guest = |id, name| Listed {
        id,
        name,
        presence: Presence::Here,
        asks: false,
    };
    let number = visiting
        .read(cx)
        .state()
        .map_or(1, |it| it.number().saturating_add(1));
    let state = TalkState::new(
        number,
        Shown {
            number,
            view: View::new(0, slide, count, Scene::Slide).expect("a slide"),
        },
        Time {
            passed: 751_000,
            is_running: true,
        },
        name("Asha"),
        vec![guest(GuestId(1), name("Mira")), guest(YOU, name("Jonas"))],
        has_control.then_some(YOU),
        None,
    );
    let state = state.expect("a talk");
    let state = state.with_signals(OwnSignals::default().into(), sent);
    say(visiting, FromHost::State(state), cx);
}

/// A slide has come, and what is known of it.
pub fn send_slide(visiting: &Entity<Visiting>, picture: Whole, note: &str, cx: &mut App) {
    let words = FromHost::Slide {
        deck: picture.deck,
        slide: picture.slide,
        size: (960.0, 540.0),
        note: Some(note.to_owned().into()),
    };
    say(visiting, words, cx);
    hear(visiting, Told::Picture(picture), cx);
}

/// What is drawn has changed like this, since the guest has come.
pub fn draw(visiting: &Entity<Visiting>, changes: Vec<Change>, cx: &mut App) {
    for (number, change) in (1..).zip(changes) {
        say(visiting, FromHost::Drawn { number, change }, cx);
    }
}

/// What the guest did has this end.
pub fn answer(visiting: &Entity<Visiting>, number: u32, outcome: Outcome, cx: &mut App) {
    say(visiting, FromHost::Answer { number, outcome }, cx);
}

/// The connection was measured, with so many milliseconds there and back.
pub fn measure(visiting: &Entity<Visiting>, latency: u64, cx: &mut App) {
    let quality = Quality {
        way: Way::Direct,
        latency: Duration::from_millis(latency),
        jitter: Duration::from_millis(latency / 12),
        loss: Some(Loss { lost: 0, of: 30 }),
        delay: None,
        to_guest: 1_240_000,
        from_guest: 320,
    };
    hear(visiting, Told::Measured(quality), cx);
}

/// The connection is gone.
pub fn lose(visiting: &Entity<Visiting>, why: Gone, cx: &mut App) {
    hear(visiting, Told::Lost(why), cx);
}
