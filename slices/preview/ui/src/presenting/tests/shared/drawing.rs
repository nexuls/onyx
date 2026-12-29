//! The hand of a guest beside that of the speaker (TLK-09).

use onyx_preview::{Form, Hue, Mark, Shape, Spot, Width};

use super::*;

const PEN: Brush = Brush::Pen(Hue::Blue, Width::Thick);

const fn at(x: f32, y: f32) -> Spot {
    Spot { x, y }
}

impl Hall {
    fn guest(&mut self, handle: &TalkHandle, touches: impl IntoIterator<Item = Touch>) {
        for touch in touches {
            self.look.hand.update(|_, cx| handle.touch(touch, cx));
        }
    }

    /// How many marks others are told of on the slide that is on.
    fn told(&mut self, handle: &TalkHandle) -> usize {
        let slide = self.slide();
        let drawn = self.look.hand.update(|_, cx| handle.drawn(cx));
        let on = drawn.iter().find(|(it, _)| *it == slide);
        on.map_or(0, |(_, marks)| marks.len())
    }
}

#[gpui_kit::test]
async fn a_guest_draws_beside_the_speaker(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    let (handle, listener) = listen(&mut hall);
    listener.news.take();
    hall.keys(Part::Speaker, "l");
    hall.guest(
        &handle,
        [
            Touch::Press(PEN, at(10.0, 10.0)),
            Touch::Pull(vec![at(40.0, 10.0), at(9e9, 60.0)], Form::Free),
        ],
    );
    assert!(listener.news.take().contains(&TalkNews::Drawn));
    // What is not finished is told as well, and nothing falls beside the slide.
    assert_eq!(
        (hall.told(&handle), hall.read(|talk| talk.ink.is_empty())),
        (1, true)
    );
    let page = hall.read(|talk| talk.deck.pages()[2]);
    hall.guest(&handle, [Touch::Lift]);
    let mark = hall.read(|talk| talk.ink.on(2)[0].clone());
    let Mark::Stroke { points, .. } = &*mark else {
        unreachable!("{mark:?}");
    };
    assert_eq!(points.last(), Some(&at(page.width, 60.0)));
    assert_eq!(
        hall.read(|talk| talk.hand.tool),
        Tool::Laser,
        "the speaker has theirs"
    );

    // Undo is for everybody the same.
    hall.guest(&handle, [Touch::Undo]);
    assert_eq!(hall.told(&handle), 0);
    hall.keys(Part::Speaker, "ctrl-y");
    assert_eq!(hall.told(&handle), 1);
}

#[gpui_kit::test]
async fn the_hand_of_a_guest_ends_with_the_slide_or_the_guest(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    let (handle, _listener) = listen(&mut hall);
    let shape = Brush::Shape(Shape::Arrow, Hue::Red, Width::Medium);
    let begin = || {
        let to = vec![at(90.0, 90.0)];
        [
            Touch::Press(shape, at(10.0, 10.0)),
            Touch::Pull(to, Form::Free),
        ]
    };
    hall.guest(&handle, begin());
    hall.keys(Part::Speaker, "right");
    // The rest of the line was meant for the slide before.
    hall.guest(
        &handle,
        [Touch::Pull(vec![at(5.0, 5.0)], Form::Free), Touch::Lift],
    );
    assert_eq!(
        hall.read(|talk| (talk.ink.on(2).len(), talk.ink.on(3).len())),
        (1, 0)
    );
    hall.guest(&handle, begin());
    hall.look.hand.update(|_, cx| handle.rest(cx));
    assert_eq!(hall.read(|talk| talk.ink.on(3).len()), 1);

    hall.guest(&handle, [Touch::Point(Some(at(50.0, 50.0)))]);
    assert!(hall.labels(Part::Audience, "Laser of the guest"));
    let lasers = hall.look.hand.update(|_, cx| handle.lasers(cx));
    assert_eq!((lasers.slide, lasers.guest), (3, Some(at(50.0, 50.0))));
    hall.look.hand.update(|_, cx| handle.rest(cx));
    assert!(!hall.labels(Part::Audience, "Laser of the guest"));
}

#[gpui_kit::test]
async fn a_guest_writes_and_changes_words(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    let (handle, _listener) = listen(&mut hall);
    let write = |words: &str, hue, instead| Touch::Write {
        at: at(100.0, 100.0),
        words: words.into(),
        hue,
        width: Width::Medium,
        length: 80.0,
        instead,
    };
    hall.guest(&handle, [write("Look here", Hue::Blue, None)]);
    assert!(hall.labels(Part::Audience, "Look here"));
    let begin = Some(at(100.004, 100.0));
    hall.guest(&handle, [write("And here", Hue::Red, begin)]);
    let marks = hall.read(|talk| talk.ink.on(2));
    let [mark] = &marks[..] else {
        unreachable!("{marks:?}");
    };
    // It keeps its colour.
    assert!(matches!(&**mark, Mark::Text { words, hue: Hue::Blue, .. } if words == "And here"));
    hall.guest(&handle, [write("", Hue::Red, begin)]);
    assert!(hall.read(|talk| talk.ink.on(2).is_empty()));
}

/// A program can draw faster than any hand, and everybody would have to paint it.
#[gpui_kit::test]
async fn a_guest_who_never_stops_is_stopped(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    let (handle, _listener) = listen(&mut hall);
    let mut places = (0_u16..700)
        .cycle()
        .map(|it| at(f32::from(it), f32::from(it % 400)));
    let mut path = || Touch::Pull(places.by_ref().take(64).collect(), Form::Free);
    let weight = |hall: &mut Hall| hall.read(|talk| talk.ink.weight());
    for _ in 0..40 {
        // In one go, since the tests paint after each.
        hall.look.hand.update(|_, cx| {
            handle.touch(Touch::Press(PEN, at(0.0, 0.0)), cx);
            for _ in 0..30 {
                handle.touch(path(), cx);
            }
            handle.touch(Touch::Lift, cx);
        });
    }
    let full = weight(&mut hall);
    assert!((25_000..30_000).contains(&full), "{full}");
    // The longest way over all of it.
    let begin = std::time::Instant::now();
    let far = (0_u8..64).map(|it| at(700.0 * f32::from(it % 2), 6.0 * f32::from(it)));
    hall.guest(
        &handle,
        [
            Touch::Press(Brush::Eraser, at(0.0, 0.0)),
            Touch::Pull(far.collect(), Form::Free),
            Touch::Lift,
        ],
    );
    let took = begin.elapsed();
    assert!(weight(&mut hall) < full);
    // Nobody has to wait for it, not even in a program that is not optimized.
    assert!(took.as_millis() < 1000, "{took:?}");
    hall.guest(&handle, [Touch::Press(PEN, at(0.0, 0.0)), Touch::Lift]);
}
