//! Tests of cutting pictures and putting them together.

use super::*;

fn picture(length: usize) -> Vec<u8> {
    (0..length)
        .map(|it| u8::try_from(it % 251).unwrap())
        .collect()
}

fn take(pieces: &mut Pieces, message: &[u8]) -> Option<Whole> {
    pieces.take(&Piece::read(message).unwrap())
}

#[test]
fn a_picture_is_whole_again_in_any_order() {
    for length in [1, LONGEST, LONGEST + 1, 5 * LONGEST - 7] {
        let data = picture(length);
        let mut messages = cut(2, 7, Detail::Full, &data).unwrap();
        messages.reverse();
        let last = messages.pop().unwrap();
        let mut pieces = Pieces::default();
        for message in messages.iter().chain(&messages) {
            assert_eq!(take(&mut pieces, message), None);
        }
        let whole = take(&mut pieces, &last).unwrap();
        assert_eq!((whole.deck, whole.slide), (2, 7));
        assert!(whole.data == data, "{length}");
        assert!(pieces.0.is_empty());
    }
}

#[test]
fn only_a_few_are_held() {
    let data = picture(LONGEST * 2);
    let mut pieces = Pieces::default();
    for slide in 0..100 {
        let messages = cut(1, slide, Detail::Small, &data).unwrap();
        take(&mut pieces, &messages[0]);
        assert!(pieces.0.len() <= OPEN);
    }
    // The file has changed.
    take(&mut pieces, &cut(2, 0, Detail::Small, &data).unwrap()[0]);
    assert_eq!(pieces.0.len(), 1);
}

#[test]
fn nonsense_is_no_piece() {
    let good = cut(1, 1, Detail::Full, &picture(LONGEST + 5)).unwrap();
    let with = |at: usize, value: u8| {
        let mut message = good[1].clone();
        message[at] = value;
        message
    };
    for message in [
        Vec::new(),
        good[0][..HEAD].to_vec(),
        // The first of two that is too short.
        good[0][..HEAD + 9].to_vec(),
        [good[0].clone(), vec![0]].concat(),
        // Another detail, a part behind the last, none at all, and far too many.
        with(0, 2),
        with(10, 2),
        with(12, 0),
        with(11, 9),
        // All numbers as high as they can be.
        vec![255; HEAD + 1],
        [good[1][..9].to_vec(), vec![255, 255, 0, 0, 1]].concat(),
    ] {
        assert_eq!(Piece::read(&message), None);
    }
    assert_eq!(cut(1, 1, Detail::Full, &[]), None);
    assert_eq!(cut(1, 1, Detail::Full, &picture(LONGEST * 129)), None);
}
