//! The view of a guest, who only sees what the speaker's computer says (TLK-07).

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::Subscription;
use onyx_preview::{Received, Shade, Sharpness};

use super::received::{NOTE, picture, received};
use super::*;

mod drawing;

/// Nothing but the view, as in a tab.
struct Tab(GuestTalk);

impl Render for Tab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.view()
    }
}

struct Seat {
    hand: VisualTestContext,
    tab: Entity<Tab>,
    slides: Rc<Received>,
    wishes: Rc<RefCell<Vec<Stand>>>,
    _heard: Subscription,
}

const fn at(slide: usize, has_control: bool) -> GuestStand {
    GuestStand {
        stand: Stand { slide, empty: None },
        passed: Duration::from_secs(751),
        is_running: true,
        has_control,
        may_draw: has_control,
    }
}

fn sit(cx: &mut TestAppContext) -> Seat {
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        crate::init("Files", cx);
    });
    let slides = received(9);
    slides.take(2, Sharpness::Full, picture());
    let wishes = Rc::new(RefCell::new(Vec::new()));
    let (ours, heard) = (Rc::clone(&slides), Rc::clone(&wishes));
    let window = cx.add_window(|_, cx| Tab(GuestTalk::begin(ours, at(2, false), cx)));
    let tab = window.root(cx).unwrap();
    let subscription = cx.update(|cx| {
        tab.update(cx, |tab: &mut Tab, cx| {
            tab.0
                .on_wish(cx, move |_, stand, _| heard.borrow_mut().push(stand))
        })
    });
    window
        .update(cx, |tab, window, cx| window.focus(&tab.0.focus(cx), cx))
        .unwrap();
    Seat {
        hand: VisualTestContext::from_window(window.into(), cx),
        tab,
        slides,
        wishes,
        _heard: subscription,
    }
}

impl Seat {
    fn follow(&mut self, now: GuestStand) {
        let tab = self.tab.clone();
        self.hand
            .update(|_, cx| tab.update(cx, |tab, cx| tab.0.follow(now, cx)));
    }

    fn shows(&mut self, label: &str) -> bool {
        self.hand.run_until_parked();
        self.hand.update(|window, cx| {
            window.draw(cx).clear(cx);
            !window.find_all_by_label(label).is_empty()
        })
    }

    fn wait(&mut self, label: &str) {
        for _ in 0..1000 {
            if self.shows(label) {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("{label} never came");
    }

    fn keys(&mut self, keys: &str) {
        self.shows("");
        self.hand.simulate_keystrokes(keys);
        self.hand.run_until_parked();
    }

    fn wishes(&self) -> Vec<(usize, Option<Shade>)> {
        let wishes = self.wishes.take();
        wishes.iter().map(|it| (it.slide, it.empty)).collect()
    }
}

#[gpui_kit::test]
fn without_control_a_guest_only_watches(cx: &mut TestAppContext) {
    let mut seat = sit(cx);
    seat.wait("Slide 3");
    assert!(seat.shows(NOTE) && seat.shows("12:31") && seat.shows("3 / 9"));
    for missing in ["Next slide", "Pen", "End the presentation", "Stop the time"] {
        assert!(!seat.shows(missing), "{missing}");
    }
    seat.keys("right b g 5 enter escape d");
    assert_eq!(seat.wishes(), []);
    assert!(seat.shows("3 / 9") && !seat.shows("All slides"));
}

#[gpui_kit::test]
fn a_wish_changes_nothing_until_the_speaker_says_so(cx: &mut TestAppContext) {
    let mut seat = sit(cx);
    seat.follow(at(2, true));
    seat.keys("right");
    assert_eq!(seat.wishes(), [(3, None)]);
    assert!(seat.shows("3 / 9"));
    seat.follow(at(3, true));
    assert!(seat.shows("4 / 9"));
    seat.keys("w 9 enter");
    assert_eq!(seat.wishes(), [(3, Some(Shade::White)), (8, None)]);
    // An older Onyx on the other side would not draw for them.
    let mut old = at(3, true);
    old.may_draw = false;
    seat.follow(old);
    seat.keys("d");
    assert!(!seat.shows("Undo"));

    // How they look for a slide is their own matter, whatever the speaker does meanwhile.
    seat.keys("g");
    seat.follow(at(4, true));
    assert!(seat.shows("Go to slide 1"));
    seat.keys("home enter");
    assert_eq!(seat.wishes(), [(0, None)]);
    assert!(seat.shows("5 / 9") && !seat.shows("Go to slide 1"));

    // Without control, that ends as well.
    seat.keys("g");
    seat.follow(at(4, false));
    assert!(!seat.shows("Go to slide 1"));
}

#[gpui_kit::test]
fn an_empty_screen_is_told_and_can_be_searched(cx: &mut TestAppContext) {
    let mut seat = sit(cx);
    let mut now = at(2, true);
    now.stand.empty = Some(Shade::Black);
    seat.follow(now);
    seat.keys("g escape");
    assert_eq!(seat.wishes(), [], "all slides are for the guest alone");
    seat.keys("b");
    assert_eq!(seat.wishes(), [(2, None)]);
    seat.slides.take(3, Sharpness::Full, picture());
    seat.follow(at(3, true));
    seat.wait("Slide 4");
}
