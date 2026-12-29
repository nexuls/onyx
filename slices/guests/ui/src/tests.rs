//! Tests of what the speaker sees of the guests, and can do with them.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, Entity, Modifiers, TestAppContext, VisualTestContext, Window, div};
use onyx_guests::talk::{Scene, View};
use onyx_guests::{Drawn, Settings};
use onyx_ui::ActiveSettings as _;

use crate::testing::{
    Silence, ask, knock, lose, measure, meet, next, set_silent_meeting_point, signal,
};
use crate::{GuestsPanel, RemoteControl, Sharing, SharingEvent, SignalBanner};

/// The button above the panel, as in the speaker view.
struct Stage {
    button: Entity<RemoteControl>,
    panel: Entity<GuestsPanel>,
    banner: Entity<SignalBanner>,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let all = div().size_full().flex().flex_col();
        all.child(self.button.clone())
            .child(self.banner.clone())
            .child(self.panel.clone())
    }
}

struct Look {
    hand: VisualTestContext,
    sharing: Entity<Sharing>,
    button: Entity<RemoteControl>,
    events: Rc<RefCell<Vec<SharingEvent>>>,
}

fn open(cx: &mut TestAppContext) -> Look {
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&events);
    let view = View::new(0, 2, 9, Scene::Slide).unwrap();
    let sharing = cx.update(|cx| {
        let now = cx.background_executor().now();
        let sharing = cx.new(|_| Sharing::new(view, true, (Duration::ZERO, true), now, None));
        cx.subscribe(&sharing, move |_, event, _| {
            heard.borrow_mut().push(event.clone());
        })
        .detach();
        sharing
    });
    let ours = sharing.clone();
    let window = cx.add_window(|_, cx| Stage {
        button: cx.new(|cx| RemoteControl::new(ours.clone(), cx)),
        banner: cx.new(|cx| SignalBanner::of_talk(ours.clone(), cx)),
        panel: cx.new(|cx| GuestsPanel::new(ours, cx)),
    });
    let button = window.read_with(cx, |stage, _| stage.button.clone());
    let hand = VisualTestContext::from_window(window.into(), cx);
    Look {
        button: button.unwrap(),
        hand,
        sharing,
        events,
    }
}

impl Look {
    /// A talk that is shared.
    fn shared(cx: &mut TestAppContext) -> (Self, Silence) {
        let mut look = open(cx);
        let silence = look.hand.update(|_, cx| set_silent_meeting_point(cx));
        look.click("Remote control");
        let sharing = look.sharing.clone();
        look.hand.update(|_, cx| meet(&sharing, cx));
        (look, silence)
    }

    fn shows(&mut self, label: &str) -> bool {
        self.hand.run_until_parked();
        self.hand.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.try_find_by_label(label).is_some()
        })
    }

    #[track_caller]
    fn click(&mut self, label: &str) {
        assert!(self.shows(label), "{label}");
        let place = (self.hand).update(|window, _| window.find_by_label(label).bounds().center());
        self.hand.simulate_click(place, Modifiers::default());
        self.hand.run_until_parked();
    }

    /// As without a status bar.
    fn with_sign(&mut self) {
        let button = self.button.clone();
        let sign = |cx: &mut gpui_kit::App| button.update(cx, |it, cx| it.set_sign(true, cx));
        self.hand.update(|_, cx| sign(cx));
    }

    fn guest(&mut self, act: impl FnOnce(&Entity<Sharing>, &mut gpui_kit::App)) {
        let sharing = self.sharing.clone();
        self.hand.update(|_, cx| act(&sharing, cx));
    }
}

#[gpui_kit::test]
fn without_a_meeting_point_it_says_what_to_do(cx: &mut TestAppContext) {
    let mut look = open(cx);
    look.click("Remote control");
    let words = "No meeting point is set. Guests find you through it. Enter its address in the \
                 settings, under Preview.";
    assert!(look.shows(words) && !look.shows("The link as a QR code"));
    assert_eq!(look.events.take(), []);
}

#[gpui_kit::test]
fn the_speaker_lets_in_and_hands_control_on(cx: &mut TestAppContext) {
    let (mut look, _silence) = Look::shared(cx);
    assert_eq!(look.events.take(), [SharingEvent::Began]);
    assert!(look.shows("The link as a QR code") && look.shows("No guests yet"));

    look.guest(|it, cx| knock(it, 1, "Mira", cx));
    look.guest(|it, cx| knock(it, 2, "Jonas", cx));
    look.click("Refuse Jonas");
    look.click("Admit Mira");
    assert!(look.shows("1 guest") && !look.shows("Jonas wants to join"));
    // The code makes room, and can be had back.
    assert!(!look.shows("The link as a QR code"));
    look.click("Show the code");
    assert!(look.shows("The link as a QR code"));

    // Who has no control changes nothing.
    look.guest(|it, cx| next(it, 1, 0, cx));
    look.guest(|it, cx| ask(it, 1, cx));
    assert!(look.shows("Mira: Asks for control"));
    assert_eq!(look.events.take(), []);
    look.click("Give control to Mira");
    assert!(look.shows("Mira: Has control"));
    look.click("Take control back from Mira");
    assert!(look.shows("Mira: Watching") && look.shows("Host (you): Has control"));
    look.click("Give control to Mira");
    look.click("Take control back");
    assert!(look.shows("Host (you): Has control"));
    look.click("Remove Mira");
    assert!(look.shows("No guests yet"));
}

#[gpui_kit::test]
fn a_guest_with_control_asks_for_a_slide_of_the_audience(cx: &mut TestAppContext) {
    let (mut look, _silence) = Look::shared(cx);
    look.guest(|it, cx| knock(it, 1, "Mira", cx));
    look.click("Admit Mira");
    look.click("Give control to Mira");
    look.events.take();
    look.guest(|it, cx| next(it, 1, 1, cx));
    let wanted = View::new(0, 3, 9, Scene::Slide).unwrap();
    assert_eq!(look.events.take(), [SharingEvent::Wanted(wanted)]);
    look.guest(|it, cx| {
        it.update(cx, |it, cx| it.seen(3, Scene::Slide, Drawn::Yes, cx));
    });
    assert_eq!(look.events.take(), []);
}

#[gpui_kit::test]
fn whoever_knocks_is_seen_with_the_panel_closed(cx: &mut TestAppContext) {
    let (mut look, _silence) = Look::shared(cx);
    look.click("No guests yet");
    assert!(!look.shows("The link as a QR code"));
    assert!(look.shows("You have control"));
    look.guest(|it, cx| knock(it, 1, "Mira", cx));
    assert!(look.sharing.read_with(&look.hand, |it, _| it.has_knock()));
    assert!(look.shows("Mira wants to join") && !look.shows("The link as a QR code"));

    look.click("Admit Mira");
    look.guest(|it, cx| ask(it, 1, cx));
    assert!(look.shows("You have control. Mira asks for it."));
    look.click("Guests");
    look.click("Give control to Mira");
    look.click("Notes");
    assert!(look.shows("Mira has control") && !look.shows("Mira: Has control"));
    look.click("1 guest");
    look.click("Show the code");
    look.click("Guests see my notes");
    assert!(
        !look
            .hand
            .update(|_, cx| cx.settings::<Settings>().shows_notes)
    );
    look.click("Others can ask to join");
    look.guest(|it, cx| knock(it, 2, "Jonas", cx));
    assert!(!look.shows("Jonas wants to join"));
    look.events.take();
    look.click("Stop remote control");
    assert_eq!(look.events.take(), [SharingEvent::Ended]);
    assert!(look.shows("Remote control") && !look.shows("Guests see my notes"));
}

#[gpui_kit::test]
fn the_speaker_chooses_a_name(cx: &mut TestAppContext) {
    let (mut look, _silence) = Look::shared(cx);
    // Nothing is kept with Escape, and an empty field stands for the usual name.
    for (typed, keys, name) in [
        ("Rao", "enter", "Rao"),
        ("x", "escape", "Rao"),
        ("", "backspace enter", "Host"),
    ] {
        look.click("Change your name");
        look.hand.simulate_input(typed);
        look.hand.simulate_keystrokes(keys);
        assert!(look.shows(&format!("{name} (you): Has control")), "{typed}");
    }
}

#[gpui_kit::test]
fn the_speaker_sees_how_good_the_connections_are(cx: &mut TestAppContext) {
    let (mut look, _silence) = Look::shared(cx);
    assert!(!look.shows("Show connections"), "there are none");
    for (line, name) in (1..).zip(["Mira", "Jonas"]) {
        look.guest(|it, cx| knock(it, line, name, cx));
        look.click(&format!("Admit {name}"));
    }
    look.click("Show connections");
    assert!(look.shows("Mira: measuring the connection"));
    look.guest(|it, cx| measure(it, 1, 42, cx));
    look.guest(|it, cx| measure(it, 2, 640, cx));
    assert!(look.shows("Mira: good connection, direct"));
    assert!(look.shows("Jonas: poor connection, direct"));

    // The button tells of the worst one, and then of the one with control.
    look.with_sign();
    assert!(look.shows("2 guests, poor connection"));
    look.click("Give control to Mira");
    assert!(look.shows("2 guests, good connection"));
    look.guest(|it, cx| lose(it, 1, cx));
    assert!(look.shows("Mira: not connected") && look.shows("2 guests"));
    look.click("Hide connections");
    assert!(!look.shows("Mira: not connected"));
}

/// It is gone again after a moment, also when nobody is left who has sent it.
#[gpui_kit::test]
fn the_speaker_sees_a_signal_for_a_moment(cx: &mut TestAppContext) {
    let (mut look, _silence) = Look::shared(cx);
    look.guest(|it, cx| knock(it, 1, "Mira", cx));
    look.click("Admit Mira");
    look.guest(|it, cx| signal(it, 1, "Question", cx));
    assert!(look.shows("Mira: Question"));
    look.guest(|it, cx| lose(it, 1, cx));
    assert!(look.shows("Mira: Question"));
    look.hand.executor().advance_clock(Duration::from_secs(8));
    assert!(!look.shows("Mira: Question"));
}
