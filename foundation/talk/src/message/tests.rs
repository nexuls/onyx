//! Tests of what is read, and above all of what is not.

use super::*;
use crate::{Deed, Listed, MOST_GUESTS, Presence, Scene, Shown, Time, View};

fn listed(id: u32) -> Listed {
    Listed {
        id: GuestId(id),
        name: GuestName::parse(&"क".repeat(36)).unwrap().numbered(100),
        presence: Presence::Here,
        asks: true,
    }
}

fn state(guests: u32, control: Option<u32>) -> Option<TalkState> {
    let view = View::new(1, 11, 44, Scene::Slide).unwrap();
    let time = Time {
        passed: 751_000,
        is_running: true,
    };
    let deed = Deed {
        who: GuestName::parse("Asha").unwrap(),
        action: Action::GoTo(11),
    };
    TalkState::new(
        57,
        Shown { number: 9, view },
        time,
        GuestName::parse("Host").unwrap(),
        (0..guests).map(listed).collect(),
        control.map(GuestId),
        Some(deed),
    )
}

#[test]
fn what_a_guest_says_is_read_again() {
    let act = |action| {
        FromGuest::Act(Act {
            number: 3,
            seen: 9,
            action,
        })
    };
    let name = GuestName::parse("Asha").unwrap();
    for message in [
        FromGuest::Join { version: 1, name },
        FromGuest::Return {
            version: 1,
            pass: Pass::new([255; 16]),
        },
        FromGuest::AskForControl,
        act(Action::Next),
        act(Action::GoTo(43)),
        FromGuest::Leave,
    ] {
        let text = message.write();
        assert_eq!(FromGuest::read(&text).unwrap(), message, "{text}");
    }
    // The page writes these by hand.
    let text = r#"{"t":"act","number":3,"seen":9,"action":{"go_to":43}}"#;
    assert_eq!(FromGuest::read(text).unwrap(), act(Action::GoTo(43)));
}

#[test]
fn what_the_host_says_is_read_again() {
    let all = u32::try_from(MOST_GUESTS).unwrap();
    for message in [
        FromHost::Wait,
        FromHost::Sorry {
            why: Sorry::OtherVersion(2),
        },
        FromHost::State(state(all, Some(3)).unwrap()),
        FromHost::Answer {
            number: 3,
            outcome: Outcome::Done,
        },
        FromHost::Slide {
            deck: 1,
            slide: 43,
            size: (960.0, 540.0),
            note: Some(Note::from("\"\n".repeat(20_000))),
        },
    ] {
        assert_eq!(FromHost::read(&message.write()).unwrap(), message);
    }
}

#[test]
fn nonsense_is_not_read() {
    for text in [
        "",
        "{}",
        r#"{"t":"open","path":"/etc/passwd"}"#,
        r#"{"t":"join","version":1,"name":"\u202e"}"#,
        r#"{"t":"act","number":-1,"seen":9,"action":"next"}"#,
        r#"{"t":"act","number":1,"seen":9,"action":"end"}"#,
    ] {
        assert!(FromGuest::read(text).is_err(), "{text}");
    }
    let long = format!("{}{}", FromGuest::Leave.write(), " ".repeat(5000));
    assert!(matches!(
        FromGuest::read(&long),
        Err(Unreadable::TooLong(_))
    ));
}

#[test]
fn a_state_that_contradicts_itself_is_not_read() {
    assert_eq!(state(2, Some(7)), None);
    assert_eq!(state(21, None), None);
    let text = FromHost::State(state(1, Some(0)).unwrap()).write();
    for (right, wrong) in [
        (r#""slide":11"#, r#""slide":44"#),
        (r#""control":0"#, r#""control":1"#),
    ] {
        assert!(text.contains(right), "{text}");
        assert!(FromHost::read(&text.replace(right, wrong)).is_err());
    }
}
