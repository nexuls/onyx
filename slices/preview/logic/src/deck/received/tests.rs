//! Tests with a real helper, which is that of the tests of the queue.

use std::io::Cursor;

use image::{Rgb, RgbImage};
use onyx_platform::confined::Program;

use super::*;

const PAGE: PageSize = PageSize {
    width: 200.0,
    height: 100.0,
};

/// Twice as wide as high, with a red left half and a blue right one.
fn picture(width: u32) -> Vec<u8> {
    let halves = |x, _| {
        Rgb(if x < width / 2 {
            [255, 0, 0]
        } else {
            [0, 0, 255]
        })
    };
    let image = RgbImage::from_fn(width, width / 2, halves);
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}

fn deck(slides: usize) -> Received {
    let slides = vec![(PAGE, String::new()); slides];
    let arguments = [
        "--exact",
        "queue::tests::helper",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ];
    let program = Program::this(&arguments).unwrap();
    let desk = || Ok(Desk::Helper(crate::helper::start(program)));
    Received::with(slides, desk).unwrap()
}

const fn part(scale: f32, left: u32, width: u16, height: u16) -> PagePart {
    PagePart {
        scale,
        left,
        top: 0,
        width,
        height,
    }
}

const WHOLE: PagePart = part(4.0, 0, 800, 400);

#[test]
fn a_slide_is_shown_when_it_has_come() {
    let deck = deck(3);
    let (second, first) = (deck.part(1, WHOLE), deck.part(0, WHOLE));
    deck.take(0, Sharpness::Full, picture(1000));
    // The one that was asked for first does not hold up the other.
    let drawn = first.recv_blocking().unwrap().unwrap();
    assert_eq!((drawn.size().width, drawn.size().height), (800, 400));
    assert!(second.is_empty());
    deck.take(1, Sharpness::Full, picture(40));
    assert_eq!(second.recv_blocking().unwrap().unwrap().size().width, 40);
    // There is no such slide.
    assert!(deck.part(3, WHOLE).recv_blocking().is_err());
    let never = deck.part(2, WHOLE);
    drop(deck);
    assert!(never.recv_blocking().is_err());
}

#[test]
fn a_small_picture_is_not_enough_for_the_slide() {
    let deck = deck(1);
    let (large, small) = (deck.part(0, WHOLE), deck.part(0, part(2.0, 0, 400, 200)));
    deck.take(0, Sharpness::Small, picture(400));
    assert_eq!(small.recv_blocking().unwrap().unwrap().size().width, 400);
    assert!(large.is_empty());
    deck.take(0, Sharpness::Full, picture(1600));
    assert_eq!(large.recv_blocking().unwrap().unwrap().size().width, 800);
}

#[test]
fn a_part_shows_what_is_there() {
    let deck = deck(1);
    deck.take(0, Sharpness::Full, picture(1000));
    // The second quarter and the third, seen very close.
    let drawn = deck.part(0, part(20.0, 1000, 2000, 2000)).recv_blocking();
    let drawn = drawn.unwrap().unwrap();
    assert_eq!((drawn.size().width, drawn.size().height), (500, 500));
    let (row, _) = drawn.pixels().as_chunks::<4>();
    let red = row.iter().take(500).filter(|it| it[2] == 255).count();
    assert_eq!(red, 250);
}

#[test]
fn only_pictures_are_taken() {
    let deck = deck(1);
    let answer = deck.part(0, WHOLE);
    for wrong in [
        &b"%PDF-1.4"[..],
        b"<svg xmlns='http://www.w3.org/2000/svg'/>",
        b"",
    ] {
        deck.take(0, Sharpness::Full, wrong.to_vec());
    }
    deck.take(7, Sharpness::Full, picture(10));
    assert!(answer.is_empty());
    // It begins like one, and the helper finds out.
    deck.take(0, Sharpness::Full, picture(1000)[..60].to_vec());
    assert!(answer.recv_blocking().unwrap().is_err());
}

#[test]
fn a_deck_has_slides_that_can_be() {
    assert!(Received::new(Vec::new()).is_none());
    let endless = PageSize {
        width: f32::NAN,
        height: 1.0,
    };
    assert!(Received::new(vec![(endless, String::new())]).is_none());
    assert_eq!(deck(2).note(0), None);
    let slides = [(PAGE, String::new()), (PAGE, "Begin slowly".into())];
    let deck = Received::new(slides.into()).unwrap();
    assert_eq!(
        (deck.note(0), deck.note(1)),
        (Some(""), Some("Begin slowly"))
    );
}

#[test]
fn words_that_come_later_keep_the_pictures() {
    let first = deck(2);
    let answer = first.part(1, WHOLE);
    first.take(0, Sharpness::Full, picture(1000));
    let square = PageSize {
        width: 100.0,
        height: 100.0,
    };
    let slides = vec![(square, "Begin with the harbour".to_owned()); 2];
    assert!(first.described(slides[..1].to_vec()).is_none());
    let later = first.described(slides).unwrap();
    drop(first);
    assert_eq!(
        (later.has(0), later.has(1), later.loaded()),
        (true, false, 1)
    );
    assert_eq!(later.pages(), [square, square]);
    // Whoever asked before still gets an answer.
    later.take(1, Sharpness::Full, picture(1000));
    assert!(answer.recv_blocking().unwrap().is_ok());
}
