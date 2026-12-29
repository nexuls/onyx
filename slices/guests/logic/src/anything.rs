//! Messages of guests as a program would make them that tries everything, for the tests.

use onyx_talk::{
    Act, Action, Brush, FromGuest, GuestName, Pass, Path, Place, SignalWords, Touch, VERSION,
};
use proptest::prelude::*;

fn place() -> impl Strategy<Value = Place> + Clone {
    let far = prop_oneof![any::<i32>(), Just(i32::MIN), Just(i32::MAX), 0..100_000];
    (far.clone(), far).prop_map(|(x, y)| Place(x, y))
}

/// Something that our page could say as well.
pub(crate) fn words() -> impl Strategy<Value = FromGuest> + Clone {
    let touch = prop_oneof![
        proptest::option::of(place()).prop_map(Touch::Point),
        place().prop_map(|at| Touch::Press {
            brush: Brush::Eraser,
            at
        }),
        (
            proptest::collection::vec(place(), 0..=Path::MOST),
            any::<bool>()
        )
            .prop_map(|(to, even)| Touch::Pull {
                to: Path::try_from(to).unwrap(),
                even
            }),
        Just(Touch::Lift),
        Just(Touch::ClearAll),
    ];
    let action = prop_oneof![
        Just(Action::Next),
        Just(Action::Black),
        any::<u32>().prop_map(Action::GoTo),
    ];
    prop_oneof![
        (any::<u16>(), "\\PC{1,40}").prop_filter_map("a name", |(version, name)| {
            let name = GuestName::parse(&name).ok()?;
            Some(FromGuest::Join { version, name })
        }),
        any::<[u8; 16]>().prop_map(|pass| FromGuest::Return {
            version: VERSION,
            pass: Pass::new(pass)
        }),
        Just(FromGuest::AskForControl),
        (any::<u32>(), 0..4_u32, action).prop_map(|(number, seen, action)| FromGuest::Act(Act {
            number,
            seen,
            action
        })),
        (any::<u32>(), 0..4_u32, touch).prop_map(|(number, seen, touch)| FromGuest::Touch {
            number,
            seen,
            touch
        }),
        Just(FromGuest::AskForDrawings),
        "[a-z]{1,20}".prop_map(|words| FromGuest::Signal {
            words: SignalWords::parse(&words).unwrap()
        }),
        Just(FromGuest::Leave),
    ]
}
