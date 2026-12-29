//! Slides that come as pictures from somebody else, in the views of a talk (TLK-07).

use std::io::Cursor;
use std::rc::Rc;

use image::{ImageFormat, RgbImage};
use onyx_preview::{PageSize, Received, Sharpness};

use super::*;

pub(super) const NOTE: &str = "Begin with the harbour";

pub(super) fn picture() -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let image = RgbImage::new(160, 90);
    image.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}

pub(super) fn received(slides: usize) -> Rc<Received> {
    let page = PageSize {
        width: 960.0,
        height: 540.0,
    };
    Rc::new(Received::new(vec![(page, NOTE.into()); slides]).unwrap())
}

#[gpui_kit::test]
async fn a_received_slide_is_on_when_it_has_come(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    let slides = received(5);
    slides.take(2, Sharpness::Full, picture());
    let deck = Deck::Received(Rc::clone(&slides));
    let talk = hall.talk.clone();
    hall.look
        .hand
        .update(|_, cx| talk.update(cx, |talk, cx| talk.renew(deck, cx)));
    hall.wait();
    assert_eq!(hall.read(|talk| talk.show.count()), 5);
    assert!(hall.labels(Part::Speaker, NOTE));
    // The one before stays on screen until the next one is there.
    hall.keys(Part::Audience, "right");
    for _ in 0..20 {
        let clock = hall.look.hand.executor();
        clock.advance_clock(Duration::from_millis(50));
        std::thread::sleep(Duration::from_millis(2));
        assert!(!hall.labels(Part::Audience, "Slide 4"));
        assert!(hall.labels(Part::Audience, "Slide 3"));
    }
    slides.take(3, Sharpness::Full, picture());
    hall.wait();
    assert_eq!(hall.slide(), 3);
}
