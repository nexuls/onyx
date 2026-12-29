//! Tests of a host and a guest whose boards have to stay the same.

use onyx_talk::{FromHost, Tint};
use proptest::prelude::*;

use super::*;

fn stroke(tint: Tint, count: i32) -> Mark {
    Mark::Stroke {
        points: (0..count).map(|it| Place(it, it * 7)).collect(),
        tint,
        width: 300,
    }
}

fn words(words: &str) -> Mark {
    Mark::Text {
        at: Place(1, 2),
        words: words.into(),
        tint: Tint::Blue,
        height: 2000,
        length: 9000,
    }
}

/// Few kinds, so that many are alike.
fn mark() -> impl Strategy<Value = Mark> {
    prop_oneof![
        (1..5).prop_map(|count| stroke(Tint::Red, count)),
        (1..5).prop_map(|count| stroke(Tint::Green, count)),
        Just(words("here")),
    ]
}

proptest! {
    #[test]
    fn a_guest_has_the_same_after_each_change(
        states in prop::collection::vec((0..3_u32, prop::collection::vec(mark(), 0..8)), 1..30),
    ) {
        let (mut host, mut guest) = (Board::default(), Board::default());
        for (slide, marks) in states {
            let wanted: Vec<_> = marks.iter().cloned().map(Arc::new).collect();
            for change in host.draw(slide, marks) {
                prop_assert!(guest.take(change));
            }
            prop_assert_eq!(host.on(slide), &wanted);
            prop_assert_eq!(guest.on(slide), &wanted);
        }
        let mut late = Board::default();
        for change in host.whole() {
            prop_assert!(late.take(change));
        }
        for (slide, marks) in host.slides() {
            prop_assert_eq!(late.on(slide), marks);
        }
    }
}

#[test]
fn a_line_that_goes_on_is_not_sent_again() {
    let mut board = Board::default();
    board.draw(0, vec![words("a"), stroke(Tint::Red, 2)]);
    let changes = board.draw(0, vec![words("a"), stroke(Tint::Red, 4)]);
    let points = vec![Place(2, 14), Place(3, 21)];
    let (slide, at) = (0, 1);
    assert_eq!(changes, [Change::Grow { slide, at, points }]);
    assert_eq!(board.draw(0, vec![words("a"), stroke(Tint::Red, 4)]), []);
    // The eraser takes one from the middle, and the others are not sent again.
    let after = board.draw(0, vec![stroke(Tint::Red, 4)]);
    assert!(
        matches!(&after[..], [Change::Marks { at: 0, gone: 1, marks, .. }] if marks.is_empty())
    );
}

#[test]
fn much_goes_in_messages_that_fit() {
    let mut board = Board::default();
    let marks: Vec<_> = (0..40).map(|_| stroke(Tint::Red, 2500)).collect();
    let changes = board.draw(3, marks);
    assert!(changes.len() > 10);
    let mut guest = Board::default();
    for change in changes {
        let text = FromHost::Drawn { number: 1, change }.write();
        let Ok(FromHost::Drawn { change, .. }) = FromHost::read(&text) else {
            unreachable!("{} bytes", text.len());
        };
        assert!(guest.take(change));
    }
    assert_eq!(guest, board);
}

#[test]
fn what_makes_no_sense_changes_nothing() {
    let mut board = Board::default();
    board.draw(0, vec![words("a")]);
    let before = board.clone();
    let marks = |at, gone| Change::Marks {
        slide: 0,
        at,
        gone,
        marks: vec![words("b")],
    };
    let grow = |at| Change::Grow {
        slide: 0,
        at,
        points: vec![Place(0, 0)],
    };
    for change in [
        marks(2, 0),
        marks(0, 2),
        marks(1, u32::MAX),
        grow(0),
        grow(1),
    ] {
        assert!(!board.take(change.clone()), "{change:?}");
    }
    assert_eq!(board, before);
}
