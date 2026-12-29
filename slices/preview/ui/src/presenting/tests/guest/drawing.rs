//! What a guest with control draws, which only the speaker's computer can show (TLK-09).

use std::sync::Arc;

use gpui_kit::{MouseButton, MouseMoveEvent, Pixels, Point, point, px};
use onyx_preview::{Form, Hue, Mark, Pen, Spot, Width};

use super::*;

/// The seat, and what the hand has done.
struct Drawer {
    seat: Seat,
    touches: Rc<RefCell<Vec<Touch>>>,
    _heard: Subscription,
}

fn drawer(cx: &mut TestAppContext) -> Drawer {
    let mut seat = sit(cx);
    seat.follow(at(2, true));
    seat.wait("Slide 3");
    let touches = Rc::new(RefCell::new(Vec::new()));
    let (tab, heard) = (seat.tab.clone(), Rc::clone(&touches));
    let subscription = seat.hand.update(|_, cx| {
        tab.update(cx, |tab, cx| {
            tab.0.on_touch(cx, move |_, touch, _| {
                heard.borrow_mut().push(touch.clone());
            })
        })
    });
    Drawer {
        seat,
        touches,
        _heard: subscription,
    }
}

impl Drawer {
    fn middle(&mut self) -> Point<Pixels> {
        self.seat.shows("");
        let find = |window: &mut Window, _: &mut App| window.find_by_label("Slide 3").bounds();
        self.seat.hand.update(find).center()
    }

    fn moves(&mut self, position: Point<Pixels>, pressed_button: Option<MouseButton>) {
        self.seat.hand.simulate_event(MouseMoveEvent {
            position,
            pressed_button,
            ..MouseMoveEvent::default()
        });
    }

    fn talk<R>(&mut self, act: impl FnOnce(&GuestTalk, &mut App) -> R) -> R {
        let tab = self.seat.tab.clone();
        self.seat
            .hand
            .update(|_, cx| tab.update(cx, |tab, cx| act(&tab.0, cx)))
    }
}

#[gpui_kit::test]
fn a_line_is_seen_when_the_speaker_has_drawn_it(cx: &mut TestAppContext) {
    let mut drawer = drawer(cx);
    drawer.seat.keys("d");
    assert!(drawer.seat.shows("Undo") && drawer.seat.shows("Red"));
    let (from, none) = (drawer.middle(), Modifiers::default());
    drawer
        .seat
        .hand
        .simulate_mouse_down(from, MouseButton::Left, none);
    let to = from + point(px(40.0), px(0.0));
    drawer.moves(to, Some(MouseButton::Left));
    drawer
        .seat
        .hand
        .simulate_mouse_up(to, MouseButton::Left, none);
    drawer.seat.keys("ctrl-z");
    let touches = drawer.touches.take();
    let [
        Touch::Press(brush, _),
        Touch::Pull(to, Form::Free),
        Touch::Lift,
        Touch::Undo,
    ] = &touches[..]
    else {
        unreachable!("{touches:?}");
    };
    assert_eq!(*brush, Brush::Pen(Hue::Red, Width::Medium));
    let is_empty = |talk: &GuestTalk, cx: &mut App| talk.handle().0.read(cx).ink.is_empty();
    assert!(drawer.talk(is_empty), "nothing is drawn here");
    assert_eq!(drawer.seat.wishes(), [], "nor does it turn the slides");

    let line = Mark::Stroke {
        points: to.clone(),
        pen: Pen {
            hue: Hue::Red,
            width: 3.0,
        },
    };
    drawer.talk(|talk, cx| talk.draw(2, Arc::new(vec![Arc::new(line)]), cx));
    assert!(!drawer.talk(is_empty));

    // The tool stays with the next slide, and goes with control.
    drawer.seat.follow(at(3, true));
    assert!(drawer.seat.shows("Undo"));
    drawer.seat.follow(at(3, false));
    assert!(!drawer.seat.shows("Undo") && !drawer.seat.shows("Pen"));
}

#[gpui_kit::test]
fn the_dot_of_a_guest_is_where_the_audience_sees_it(cx: &mut TestAppContext) {
    let mut drawer = drawer(cx);
    drawer.seat.keys("l");
    let middle = drawer.middle();
    drawer.moves(middle, None);
    let touches = drawer.touches.take();
    assert!(
        matches!(touches[..], [Touch::Point(Some(_))]),
        "{touches:?}"
    );
    assert!(!drawer.seat.shows("Laser of the guest"));
    let lasers = Lasers {
        slide: 2,
        speaker: Some(Spot { x: 5.0, y: 5.0 }),
        guest: Some(Spot { x: 50.0, y: 50.0 }),
    };
    drawer.talk(|talk, cx| talk.point(lasers, cx));
    assert!(drawer.seat.shows("Laser of the guest") && drawer.seat.shows("Laser"));
    // Another slide, and they are not on it.
    drawer.seat.follow(at(3, true));
    assert!(!drawer.seat.shows("Laser of the guest"));
    drawer.seat.follow(at(2, true));
    drawer.touches.take();
    drawer.moves(middle, None);
    drawer.seat.keys("escape");
    let touches = drawer.touches.take();
    assert_eq!(touches.last(), Some(&Touch::Point(None)));
}

#[gpui_kit::test]
fn words_of_a_guest_go_to_the_speaker(cx: &mut TestAppContext) {
    let mut drawer = drawer(cx);
    drawer.seat.keys("t");
    let middle = drawer.middle();
    drawer
        .seat
        .hand
        .simulate_click(middle, Modifiers::default());
    drawer.seat.shows("");
    drawer.seat.hand.simulate_input("next 3");
    drawer.seat.keys("enter");
    let touches = drawer.touches.take();
    let [Touch::Write { words, instead, .. }] = &touches[..] else {
        unreachable!("{touches:?}");
    };
    assert_eq!((words.as_str(), *instead), ("next 3", None));
    assert!(!drawer.seat.shows("next 3"));
}
