//! Tests of what a guest reads and can press.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{Context, Entity, Focusable as _, TestAppContext, VisualTestContext, Window, div};
use onyx_guests::talk::{Detail, FromHost, Outcome, Scene, Sorry, Whole};
use onyx_guests::{Gone, HostName, NotMet, Settings};
use onyx_ui::change_settings;

use super::pretended::{admit, answer, lose, measure, say, send_slide, show, signal};
use super::{VisitButtons, VisitDoor, VisitEvent, VisitPanel, Visiting};
use crate::SignalBanner;
use crate::testing::set_silent_meeting_point;

/// The page before the slides, and later what stands around them.
struct Stage {
    visiting: Entity<Visiting>,
    door: Entity<VisitDoor>,
    buttons: Entity<VisitButtons>,
    panel: Entity<VisitPanel>,
    banner: Entity<SignalBanner>,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let all = div().size_full().flex().flex_col();
        if self.visiting.read(cx).state().is_none() {
            return all.child(self.door.clone());
        }
        all.child(self.buttons.clone())
            .child(self.banner.clone())
            .child(self.panel.clone())
    }
}

struct Look {
    hand: VisualTestContext,
    visiting: Entity<Visiting>,
}

fn open(cx: &mut TestAppContext) -> Look {
    cx.executor().allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        change_settings::<Settings>(cx, |it| it.name = HostName::typed("Asha"));
    });
    let visiting = cx.update(|cx| cx.new(|_| Visiting::new(None)));
    let ours = visiting.clone();
    let window = cx.add_window(|window, cx| Stage {
        door: cx.new(|cx| VisitDoor::new(ours.clone(), window, cx)),
        buttons: cx.new(|cx| VisitButtons::new(ours.clone(), cx)),
        panel: cx.new(|cx| VisitPanel::new(ours.clone(), cx)),
        banner: cx.new(|cx| SignalBanner::of_visit(ours.clone(), cx)),
        visiting: ours,
    });
    window
        .update(cx, |stage, window, cx| {
            window.focus(&stage.door.focus_handle(cx), cx);
        })
        .unwrap();
    let hand = VisualTestContext::from_window(window.into(), cx);
    Look { hand, visiting }
}

impl Look {
    fn shows(&mut self, label: &str) -> bool {
        self.hand.run_until_parked();
        self.hand.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.try_find_by_label(label).is_some()
        })
    }

    fn click(&mut self, label: &str) {
        assert!(self.shows(label), "{label} is missing");
        let place = self
            .hand
            .update(|window, _| window.find_by_label(label).bounds().center());
        self.hand
            .simulate_click(place, gpui_kit::Modifiers::default());
        self.hand.run_until_parked();
    }

    fn happens(&mut self, happen: impl FnOnce(&Entity<Visiting>, &mut gpui_kit::App)) {
        let visiting = self.visiting.clone();
        self.hand.update(|_, cx| happen(&visiting, cx));
    }

    /// Types the code and knocks.
    fn knock(&mut self) {
        self.shows("");
        self.hand.simulate_input("7k4m q2xp 9trd");
        self.hand.simulate_keystrokes("enter");
    }
}

#[gpui_kit::test]
fn a_guest_is_told_what_is_missing(cx: &mut TestAppContext) {
    let mut look = open(cx);
    let _silence = look.hand.update(|_, cx| set_silent_meeting_point(cx));
    assert!(look.shows("Your name"));
    look.hand.simulate_input("7k4m");
    look.click("Join");
    assert!(look.shows("The code has twelve letters and digits, such as 7K4M-Q2XP-9TRD."));
    look.hand.simulate_input(" q2xp 9trd");
    // The name was taken from the settings.
    look.click("Join");
    assert!(look.shows("Connecting. This can take a few seconds."));
    look.click("Change code or name");
    assert!(look.shows("Code or link"));
}

#[gpui_kit::test]
fn without_a_meeting_point_only_a_link_helps(cx: &mut TestAppContext) {
    let mut look = open(cx);
    look.knock();
    look.shows("");
    let page = look.hand.update(|_, cx| look.visiting.read(cx).page());
    assert_eq!(page.unwrap().title, "No meeting point is set");
}

#[gpui_kit::test]
fn the_page_tells_what_a_guest_waits_for(cx: &mut TestAppContext) {
    let mut look = open(cx);
    let _silence = look.hand.update(|_, cx| set_silent_meeting_point(cx));
    look.knock();
    let title = |look: &mut Look, told: &dyn Fn(&Entity<Visiting>, &mut gpui_kit::App)| {
        look.happens(told);
        let page = look.hand.update(|_, cx| look.visiting.read(cx).page());
        page.map(|it| (it.title, it.again.is_some()))
    };
    let sorry = |why| {
        move |it: &Entity<Visiting>, cx: &mut gpui_kit::App| {
            say(it, FromHost::Sorry { why }, cx);
        }
    };
    let nobody = |it: &Entity<Visiting>, cx: &mut gpui_kit::App| lose(it, Gone::Nobody, cx);
    let silent = |it: &Entity<Visiting>, cx: &mut gpui_kit::App| {
        lose(it, Gone::NotMet(NotMet::Silent), cx);
    };
    let wait = |it: &Entity<Visiting>, cx: &mut gpui_kit::App| {
        // The connection has come back.
        it.update(cx, |it, cx| it.hear(onyx_guests::Told::Connected, cx));
        say(it, FromHost::Wait, cx);
    };
    assert_eq!(
        title(&mut look, &nobody),
        Some(("Nobody presents with this code", false))
    );
    assert_eq!(
        title(&mut look, &silent),
        Some(("The meeting point does not answer", false))
    );
    assert_eq!(
        title(&mut look, &wait),
        Some(("Waiting for the speaker", false))
    );
    assert_eq!(
        title(&mut look, &sorry(Sorry::Refused)),
        Some(("The speaker did not let you in", true))
    );
    look.click("Ask again");
    let over = |it: &Entity<Visiting>, cx: &mut gpui_kit::App| lose(it, Gone::Over, cx);
    assert_eq!(
        title(&mut look, &over),
        Some(("The presentation is over", false))
    );
}

#[gpui_kit::test]
fn a_guest_sees_who_has_control(cx: &mut TestAppContext) {
    let mut look = open(cx);
    let _silence = look.hand.update(|_, cx| set_silent_meeting_point(cx));
    look.knock();
    look.happens(admit);
    look.happens(|it, cx| show(it, (2, 9), false, cx));
    assert!(look.shows("Asha (host) has control"));
    assert!(look.shows("Ask for control"));
    look.click("Guests");
    assert!(look.shows("Jonas (you): Watching") && look.shows("Mira: Watching"));
    look.happens(|it, cx| measure(it, 42, cx));
    look.click("Show the connection");
    assert!(look.shows("Connection to the speaker: good connection, direct"));

    look.happens(|it, cx| show(it, (2, 9), true, cx));
    assert!(look.shows("Jonas (you): Has control") && !look.shows("Ask for control"));
    look.click("Notes");
    assert!(look.shows("You have control"));

    look.happens(|it, cx| lose(it, Gone::Broken, cx));
    assert!(look.shows("Connection lost. Reconnecting"));
    look.click("Leave");
    assert!(look.shows("You have left. The speaker has to let you in again if you come back."));
}

#[gpui_kit::test]
fn an_act_without_an_answer_is_told(cx: &mut TestAppContext) {
    let mut look = open(cx);
    let _silence = look.hand.update(|_, cx| set_silent_meeting_point(cx));
    look.knock();
    look.happens(admit);
    look.happens(|it, cx| show(it, (2, 9), true, cx));
    look.happens(|it, cx| it.update(cx, |it, cx| it.want(3, Scene::Slide, cx)));
    let words = "Waiting for the speaker’s computer";
    assert!(!look.shows(words));
    look.hand
        .executor()
        .advance_clock(Duration::from_millis(1100));
    assert!(look.shows(words));
    look.happens(|it, cx| answer(it, 1, Outcome::Late, cx));
    assert!(look.shows("The slide had just changed, so nothing was done."));
}

#[gpui_kit::test]
fn slides_go_to_whoever_shows_them(cx: &mut TestAppContext) {
    let mut look = open(cx);
    let _silence = look.hand.update(|_, cx| set_silent_meeting_point(cx));
    let heard = Rc::new(RefCell::new(Vec::new()));
    let ours = Rc::clone(&heard);
    let visiting = look.visiting.clone();
    look.hand.update(|_, cx| {
        cx.subscribe(&visiting, move |_, event, _| {
            ours.borrow_mut().push(event.clone());
        })
        .detach();
    });
    look.knock();
    look.happens(admit);
    let picture = Whole {
        deck: 0,
        slide: 1,
        detail: Detail::Full,
        data: vec![1],
    };
    let sent = picture.clone();
    look.happens(|it, cx| send_slide(it, sent, "Hello", cx));
    let heard = heard.take();
    assert!(matches!(
        heard.as_slice(),
        [VisitEvent::Began, VisitEvent::Described(about), VisitEvent::Picture(it)]
            if about.slide == 1 && *it == picture
    ));
}

#[gpui_kit::test]
fn a_guest_signals_without_control(cx: &mut TestAppContext) {
    let mut look = open(cx);
    let _silence = look.hand.update(|_, cx| set_silent_meeting_point(cx));
    look.knock();
    look.happens(admit);
    look.happens(|it, cx| show(it, (2, 9), false, cx));
    let can_signal = |look: &mut Look| {
        look.hand.run_until_parked();
        let now = look.hand.executor().now();
        look.visiting
            .read_with(&look.hand, |it, _| it.can_signal(now))
    };
    assert!(can_signal(&mut look));
    look.click("Question");
    // Only what the speaker says is shown.
    assert!(!can_signal(&mut look) && !look.shows("Jonas: Question"));
    look.happens(|it, cx| signal(it, "Mira", 0, cx));
    look.happens(|it, cx| signal(it, "Jonas", 2, cx));
    assert!(look.shows("Mira: 5 minutes left") && look.shows("Jonas: Question"));
    look.hand.executor().advance_clock(Duration::from_secs(4));
    assert!(can_signal(&mut look));

    look.happens(|it, cx| lose(it, Gone::Broken, cx));
    assert!(!look.shows("Jonas: Question") && !can_signal(&mut look));
}
