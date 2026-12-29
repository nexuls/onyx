//! What a guest gets first, and that they get everything.

use onyx_talk::{Piece, Pieces};

use super::*;

/// As large as three pieces, and with the number of the slide in it.
fn picture(slide: u32, detail: Detail) -> Vec<u8> {
    let size = if detail == Detail::Small { 100 } else { 40_000 };
    vec![u8::try_from(slide).unwrap(); size]
}

fn deck(count: u32) -> Pictures {
    let mut all = Pictures::default();
    all.begin(1, count as usize);
    for slide in 0..count {
        all.describe(slide, (1600.0, 900.0), None);
        for detail in [Detail::Small, Detail::Full] {
            all.add(1, slide, detail, &picture(slide, detail));
        }
    }
    all
}

/// Takes at most so many, and gives the pictures that became complete.
fn take(progress: &mut Progress, all: &Pictures, pieces: &mut Pieces, most: usize) -> Vec<Item> {
    let mut whole = Vec::new();
    for next in std::iter::from_fn(|| progress.next(all)).take(most) {
        if let Next::Piece(data) = next
            && let Some(it) = pieces.take(&Piece::read(&data).unwrap())
        {
            assert_eq!(it.data, picture(it.slide, it.detail));
            whole.push(Item::Picture(it.slide as usize, it.detail));
        }
    }
    whole
}

fn full(slide: usize) -> Item {
    Item::Picture(slide, Detail::Full)
}

#[test]
fn the_slide_that_is_on_comes_first_and_everything_comes_once() {
    let mut all = deck(9);
    all.show(4);
    let got = take(&mut Progress::default(), &all, &mut Pieces::default(), 1000);
    assert_eq!(got[..4], [full(4), full(5), full(3), full(6)]);
    let small = |slide| Item::Picture(slide, Detail::Small);
    assert_eq!(got[4..7], [small(4), small(5), small(3)]);
    assert_eq!(got.len(), 18);
}

#[test]
fn another_slide_goes_past_what_was_begun() {
    let mut all = deck(9);
    let (mut progress, mut pieces) = (Progress::default(), Pieces::default());
    // The words, and one of three pieces.
    assert_eq!(take(&mut progress, &all, &mut pieces, 2), []);
    all.show(7);
    let got = take(&mut progress, &all, &mut pieces, 1000);
    assert_eq!(got[..2], [full(7), full(0)]);
    assert_eq!(got.len(), 18);
}

#[test]
fn hurrying_through_the_slides_loses_none() {
    let mut all = deck(20);
    let (mut progress, mut pieces) = (Progress::default(), Pieces::default());
    let mut got = Vec::new();
    for slide in (0..20).chain((0..20).rev()) {
        all.show(slide);
        got.extend(take(&mut progress, &all, &mut pieces, 2));
    }
    got.extend(take(&mut progress, &all, &mut pieces, 10_000));
    got.sort();
    got.dedup();
    assert_eq!(got.len(), 40);
}

#[test]
fn a_picture_that_is_made_later_is_sent_later() {
    let mut all = Pictures::default();
    all.begin(1, 2);
    let (mut progress, mut pieces) = (Progress::default(), Pieces::default());
    assert_eq!(progress.next(&all), None);
    all.add(1, 1, Detail::Full, &picture(1, Detail::Full));
    assert_eq!(take(&mut progress, &all, &mut pieces, 10), [full(1)]);
    all.add(0, 0, Detail::Full, &picture(0, Detail::Full));
    assert_eq!(progress.next(&all), None, "of an older file");
}

#[test]
fn a_changed_file_is_sent_anew() {
    let mut all = deck(1);
    let (mut progress, mut pieces) = (Progress::default(), Pieces::default());
    assert_eq!(take(&mut progress, &all, &mut pieces, 100).len(), 2);
    all.begin(2, 1);
    assert_eq!(progress.next(&all), None);
    all.add(2, 0, Detail::Small, &picture(0, Detail::Small));
    assert_eq!(take(&mut progress, &all, &mut pieces, 100).len(), 1);
}

#[test]
fn notes_that_are_hidden_are_replaced_without_the_pictures() {
    let mut all = deck(3);
    let (mut progress, mut pieces) = (Progress::default(), Pieces::default());
    take(&mut progress, &all, &mut pieces, 1000);
    assert_eq!(progress.next(&all), None);
    all.describe(1, (16.0, 9.0), Some(Note::from("Slowly".to_owned())));
    assert!(matches!(progress.next(&all), Some(Next::Words(it)) if it.contains("Slowly")));
    assert_eq!(progress.next(&all), None);
}
