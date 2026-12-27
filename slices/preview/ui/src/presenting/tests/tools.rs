//! Tests of pointing and drawing, and of the toolbox.

use gpui_kit::{Bounds, Modifiers, MouseButton, MouseMoveEvent, Pixels, Point, point, px};
use onyx_preview::{Dock, Mark, Strip};

use super::*;

impl Hall {
    /// Where the slide is in a window, once that has found out how much room there is.
    fn sheet(&mut self, part: Part) -> Bounds<Pixels> {
        for _ in 0..2 {
            self.wait();
            self.draw(part);
        }
        let label = format!("Slide {}", self.slide() + 1);
        self.hand(part)
            .update(|window, _| window.find_by_label(&label).bounds())
    }

    fn moves(&self, part: Part, position: Point<Pixels>, pressed_button: Option<MouseButton>) {
        self.hand(part).simulate_event(MouseMoveEvent {
            position,
            pressed_button,
            ..MouseMoveEvent::default()
        });
    }

    fn drag(&self, part: Part, from: Point<Pixels>, to: Point<Pixels>) {
        let (mut hand, none) = (self.hand(part), Modifiers::default());
        self.moves(part, from, None);
        hand.simulate_mouse_down(from, MouseButton::Left, none);
        self.moves(part, from + (to - from) / 2.0, Some(MouseButton::Left));
        self.moves(part, to, Some(MouseButton::Left));
        hand.simulate_mouse_up(to, MouseButton::Left, none);
        hand.run_until_parked();
        self.draw(part);
    }

    fn click(&self, part: Part, at: Point<Pixels>) {
        self.hand(part).simulate_click(at, Modifiers::default());
        self.draw(part);
    }

    fn marks(&self) -> usize {
        self.read(|talk| talk.ink.on(talk.slide()).len())
    }

    fn tool(&self) -> Tool {
        self.read(|talk| talk.hand.tool)
    }
}

#[gpui_kit::test]
async fn the_laser_is_on_the_same_spot_everywhere(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    hall.keys(Part::Audience, "p l");
    hall.look.hand.run_until_parked();
    let slide = hall.sheet(Part::Speaker);
    let quarter = point(slide.size.width / 4.0, slide.size.height / 2.0);
    hall.moves(Part::Speaker, slide.origin + quarter, None);
    let spot = hall.read(|talk| talk.hand.at).unwrap();
    let page = hall.read(|talk| talk.document.contents().pages[2]);
    assert!((spot.x - page.width / 4.0).abs() < 1.0);
    assert!((spot.y - page.height / 2.0).abs() < 1.0);
    // Hiding the pointer looks to GPUI as if a key was pressed, and the dot stays.
    assert!(hall.labels(Part::Audience, "Laser"));
    assert!(hall.labels(Part::Speaker, "Laser"));
    hall.click(Part::Speaker, slide.center());
    assert_eq!(hall.slide(), 3);
    hall.keys(Part::Speaker, "l");
    assert_eq!(hall.tool(), Tool::Pointer);
}

#[gpui_kit::test]
async fn drawings_stay_on_their_slide(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    let slide = hall.sheet(Part::Audience);
    let (from, to) = (slide.origin + point(px(40.0), px(200.0)), slide.center());
    hall.keys(Part::Audience, "d");
    hall.drag(Part::Audience, from, to);
    hall.keys(Part::Audience, "r");
    hall.drag(Part::Audience, from, to);
    // Drawing does not turn the slides.
    assert_eq!((hall.marks(), hall.slide()), (2, 2));
    hall.keys(Part::Audience, "right");
    assert_eq!(hall.marks(), 0);
    hall.keys(Part::Audience, "left");
    assert_eq!(hall.marks(), 2);
    hall.keys(Part::Audience, "ctrl-z");
    assert_eq!(hall.marks(), 1);
    hall.keys(Part::Audience, "ctrl-y e");
    hall.drag(Part::Audience, from, from + point(px(5.0), px(0.0)));
    assert_eq!(hall.marks(), 0);
    // Both were touched at once.
    hall.keys(Part::Audience, "ctrl-z");
    assert_eq!(hall.marks(), 2);
    // The first press puts the eraser away, and only the second one ends the talk.
    hall.keys(Part::Audience, "escape");
    assert_eq!(hall.tool(), Tool::Pointer);
    hall.keys(Part::Audience, "escape");
    hall.look.keys("f5");
    let talk = hall.look.read(|view, _| view.talk()).unwrap();
    hall.talk = talk;
    hall.wait();
    assert_eq!(hall.marks(), 2);
    hall.keys(Part::Audience, "c");
    assert_eq!(hall.marks(), 0);
}

#[gpui_kit::test]
async fn words_are_written_and_changed(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    let slide = hall.sheet(Part::Audience);
    hall.keys(Part::Audience, "t");
    hall.click(Part::Audience, slide.center());
    // Letters and digits that are commands otherwise.
    hall.hand(Part::Audience).simulate_input("next 3");
    hall.keys(Part::Audience, "enter");
    let words = |hall: &Hall| {
        hall.read(
            |talk| match talk.ink.on(2).first().map(|it| (**it).clone()) {
                Some(Mark::Text { words, length, .. }) if length > 0.0 => words,
                other => panic!("{other:?}"),
            },
        )
    };
    assert_eq!((words(&hall).as_str(), hall.slide()), ("next 3", 2));
    assert_eq!(hall.read(|talk| talk.show.typed()), None);
    let inside = slide.center() + point(px(4.0), px(0.0));
    hall.click(Part::Audience, inside);
    hall.hand(Part::Audience).simulate_input("!");
    // A click beside them ends them, and does not begin others.
    hall.click(Part::Audience, slide.origin + point(px(30.0), px(30.0)));
    assert!(words(&hall).contains('!'));
    assert_eq!(hall.marks(), 1);
    hall.click(Part::Audience, inside);
    hall.hand(Part::Audience).simulate_input("?");
    hall.keys(Part::Audience, "escape");
    assert!(!words(&hall).contains('?'));
    assert_eq!(hall.tool(), Tool::Text);
}

#[gpui_kit::test]
async fn the_toolbox_comes_to_the_pointer(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    hall.sheet(Part::Audience);
    let later = |hall: &Hall, time| {
        let clock = hall.look.hand.executor();
        clock.advance_clock(time);
        // Once to begin to fade, and once when it has.
        for _ in 0..3 {
            clock.advance_clock(Duration::from_millis(200));
            hall.draw(Part::Audience);
        }
    };
    assert!(hall.labels(Part::Audience, "Toolbox"));
    later(&hall, Duration::from_secs(5));
    assert!(!hall.labels(Part::Audience, "Toolbox"));
    let corner = hall
        .hand(Part::Audience)
        .update(|window, _| point(px(60.0), window.viewport_size().height - px(40.0)));
    hall.moves(Part::Audience, corner, None);
    later(&hall, Duration::ZERO);
    assert!(hall.labels(Part::Audience, "Toolbox"));
    hall.click(Part::Audience, {
        let mut hand = hall.hand(Part::Audience);
        hand.update(|window, _| window.find_by_label("Move the toolbox").bounds().center())
    });
    assert_eq!(hall.read(|talk| talk.desk.dock), Dock::Bottom);
    // Pressing one of its buttons is not a click on the slide.
    assert_eq!(hall.slide(), 2);
    hall.moves(Part::Audience, point(px(300.0), px(9.0)), None);
    later(&hall, Duration::from_millis(500));
    assert!(!hall.labels(Part::Audience, "Toolbox"));
}

#[gpui_kit::test]
async fn the_toolbox_follows_the_hand_and_then_goes_to_the_nearest_place(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    hall.sheet(Part::Audience);
    let grip = |hall: &Hall| {
        hall.draw(Part::Audience);
        let mut hand = hall.hand(Part::Audience);
        hand.update(|window, _| window.find_by_label("Move the toolbox").bounds().center())
    };
    let (from, button) = (grip(&hall), Some(MouseButton::Left));
    let mut hand = hall.hand(Part::Audience);
    hall.moves(Part::Audience, from, None);
    hand.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    hall.moves(Part::Audience, from + point(px(9.0), px(0.0)), button);
    for up in [60.0, 100.0, 400.0] {
        let to = point(from.x + px(5.0), from.y - px(up));
        hall.moves(Part::Audience, to, button);
        let away = grip(&hall) - to;
        assert!(away.x.abs() < px(2.0) && away.y.abs() < px(2.0), "{away:?}");
        // Nothing is decided yet.
        assert_eq!(hall.read(|talk| talk.desk.dock), Dock::BottomLeft);
    }
    let end = point(from.x + px(5.0), from.y - px(400.0));
    hand.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    hall.draw(Part::Audience);
    assert_eq!(hall.read(|talk| talk.desk.dock), Dock::TopLeft);
    // It glides there, and does not jump.
    assert!((grip(&hall) - end).y.abs() < px(2.0));
    hall.look
        .hand
        .executor()
        .advance_clock(Duration::from_secs(1));
    assert!(grip(&hall).y < px(60.0));
}

#[gpui_kit::test]
async fn slides_beside_lead_to_a_slide(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    for strip in [Strip::Left, Strip::Bottom] {
        hall.keys(Part::Audience, "s");
        assert_eq!(hall.read(|talk| talk.desk.strip), strip);
        hall.wait();
        assert!(hall.labels(Part::Audience, "Go to slide 4"));
    }
    let fourth = hall
        .hand(Part::Audience)
        .update(|window, _| window.find_by_label("Go to slide 4").bounds().center());
    hall.click(Part::Audience, fourth);
    assert_eq!(hall.slide(), 3);
    hall.keys(Part::Audience, "b");
    assert!(!hall.labels(Part::Audience, "Slides beside"));
    hall.keys(Part::Audience, "b s");
    assert!(!hall.labels(Part::Audience, "Slides beside"));
}
