//! Tests of what is read, and above all of what is not.

use super::*;
use crate::{
    Deed, Hue, Listed, MOST_GUESTS, Mark, Path, Place, Presence, Scene, Sent, Shown, Signal,
    Signals, Symbol, Time, Tint, View,
};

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

/// As long as a state can be.
fn with_signals(state: TalkState) -> TalkState {
    let signal = Signal {
        words: SignalWords::parse(&"क".repeat(30)).unwrap(),
        symbol: Symbol::Question,
        hue: Hue::Yellow,
    };
    let sent = Sent {
        who: listed(1).name,
        signal: signal.clone(),
    };
    let signals = Signals::new(vec![signal; Signals::MOST]).unwrap();
    state.with_signals(signals, vec![sent; 3])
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
        FromGuest::Signal {
            words: SignalWords::parse("5 minutes left").unwrap(),
        },
        // As long as one can be.
        FromGuest::Touch {
            number: u32::MAX,
            seen: u32::MAX,
            touch: Touch::Pull {
                to: vec![Place(i32::MIN, i32::MIN); Path::MOST]
                    .try_into()
                    .unwrap(),
                even: false,
            },
        },
        FromGuest::AskForDrawings,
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
        FromHost::State(with_signals(state(all, None).unwrap())),
        FromHost::Answer {
            number: 3,
            outcome: Outcome::Done,
        },
        // As long as the host makes one, on a slide that is 100 meters wide.
        FromHost::Drawn {
            number: 1,
            change: Change::Marks {
                slide: 1,
                at: 0,
                gone: 0,
                marks: vec![Mark::Stroke {
                    points: vec![Place(28_346_457, 28_346_457); 2500],
                    tint: Tint::Red,
                    width: 1,
                }],
            },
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

/// Hosts before TLK-08 say nothing of signals, so their guests have no buttons for them.
#[test]
fn a_state_without_signals_is_read() {
    let state = state(2, None).unwrap();
    let text = FromHost::State(state.clone()).write();
    let old = text.replace(r#","signals":[],"sent":[]"#, "");
    assert_ne!(old, text);
    assert_eq!(FromHost::read(&old).unwrap(), FromHost::State(state));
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
