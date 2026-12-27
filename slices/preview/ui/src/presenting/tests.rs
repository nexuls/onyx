//! Tests of a talk with one screen and with two, as somebody at the keys sees it.

mod notes;
mod tools;

use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{AnyWindowHandle, DisplayId, TestAppContext, VisualTestContext};
use onyx_preview::testing::pdf;

use super::*;
use crate::document_view::DocumentView;
use crate::document_view::tests::{Look, open};

/// A talk, seen from one of its windows.
struct Hall {
    look: Look,
    talk: Entity<Presentation>,
}

impl Hall {
    async fn begin(pages: usize, cx: &mut TestAppContext) -> Self {
        Self::begin_with(open(&pdf(pages), cx).await)
    }

    /// Begins with the third slide.
    fn begin_with(mut look: Look) -> Self {
        look.keys("ctrl-g 3 enter f5");
        let talk = look.read(|view, _| view.talk()).unwrap();
        let mut hall = Self { look, talk };
        hall.wait();
        hall
    }

    fn read<R>(&self, read: impl FnOnce(&Presentation) -> R) -> R {
        self.talk.read_with(&self.look.hand, |talk, _| read(talk))
    }

    fn slide(&self) -> usize {
        self.read(Presentation::slide)
    }

    fn window(&self, part: Part) -> AnyWindowHandle {
        self.read(|talk| talk.window(part)).unwrap()
    }

    fn hand(&self, part: Part) -> VisualTestContext {
        VisualTestContext::from_window(self.window(part), &self.look.hand)
    }

    fn keys(&mut self, part: Part, keys: &str) {
        let mut hand = self.hand(part);
        self.draw(part);
        hand.simulate_keystrokes(keys);
        hand.run_until_parked();
    }

    fn draw(&self, part: Part) {
        let mut hand = self.hand(part);
        hand.run_until_parked();
        hand.update(|window, cx| window.draw(cx).clear(cx));
        hand.run_until_parked();
    }

    fn labels(&self, part: Part, label: &str) -> bool {
        self.draw(part);
        self.hand(part)
            .update(|window, _| !window.find_all_by_label(label).is_empty())
    }

    /// Until the slide that is on is drawn.
    fn wait(&mut self) {
        for _ in 0..2000 {
            self.look
                .hand
                .executor()
                .advance_clock(Duration::from_millis(50));
            self.look.hand.run_until_parked();
            if self.read(|talk| talk.window(Part::Audience).is_some())
                && self.labels(Part::Audience, &format!("Slide {}", self.slide() + 1))
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("the slide never came");
    }
}

fn windows(look: &Look) -> usize {
    look.hand.cx.read(|cx| cx.windows().len())
}

#[gpui_kit::test]
async fn a_talk_begins_and_ends_where_the_reader_is(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    assert_eq!((hall.slide(), windows(&hall.look)), (2, 2));
    let is_full = |window: &mut Window, _: &mut App| window.is_fullscreen();
    assert!(hall.hand(Part::Audience).update(is_full));
    hall.keys(Part::Audience, "right space pagedown left");
    hall.wait();
    assert_eq!(hall.slide(), 4);
    hall.keys(Part::Audience, "7 enter");
    assert_eq!(hall.slide(), 6);
    // Once more does not begin a second one.
    hall.look.keys("f5");
    assert_eq!(windows(&hall.look), 2);
    hall.keys(Part::Audience, "escape");
    hall.look.draw();
    assert_eq!((windows(&hall.look), hall.look.page()), (1, 6));
    assert!(hall.look.read(|view, _| view.talk()).is_none());
}

#[gpui_kit::test]
async fn the_screen_can_be_empty_or_full_of_slides(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    hall.keys(Part::Audience, "b");
    assert!(!hall.labels(Part::Audience, "Slide 3"));
    hall.keys(Part::Audience, "b");
    assert!(hall.labels(Part::Audience, "Slide 3"));
    hall.keys(Part::Audience, "g");
    assert!(hall.labels(Part::Audience, "Go to slide 1"));
    let columns = hall.read(|talk| talk.columns);
    assert!(columns > 1);
    hall.keys(Part::Audience, "home down");
    assert_eq!(
        hall.read(|talk| talk.show.scene()),
        Scene::Grid { chosen: columns }
    );
    hall.keys(Part::Audience, "escape");
    assert!(hall.labels(Part::Audience, "Slide 3"));
}

#[gpui_kit::test]
async fn with_two_screens_the_speaker_sees_more(cx: &mut TestAppContext) {
    let mut hall = {
        cx.simulate_display_added(DisplayId::new(7), None);
        Hall::begin(9, cx).await
    };
    assert_eq!(windows(&hall.look), 3);
    hall.keys(Part::Speaker, "right g");
    assert_eq!(hall.slide(), 3);
    // Only one of them has to know how a slide is looked for.
    assert!(hall.labels(Part::Speaker, "Go to slide 1"));
    assert!(!hall.labels(Part::Audience, "Go to slide 1"));
    hall.keys(Part::Speaker, "escape 5");
    assert!(!hall.labels(Part::Audience, "Go to 5"));
    let (audience, speaker) = (hall.window(Part::Audience), hall.window(Part::Speaker));
    hall.keys(Part::Speaker, "enter x");
    assert_eq!(hall.window(Part::Audience), speaker);
    assert_eq!(hall.window(Part::Speaker), audience);
    assert!(hall.labels(Part::Speaker, "Presentation tools"));
    // The speaker can do without, and the talk goes on.
    hall.keys(Part::Audience, "p");
    assert_eq!((windows(&hall.look), hall.slide()), (2, 4));
    assert_eq!(hall.window(Part::Audience), speaker);
    hall.keys(Part::Audience, "p");
    assert_eq!(windows(&hall.look), 3);
    // Whoever closes the slides ends it.
    let _ = hall
        .window(Part::Audience)
        .update(&mut hall.look.hand, |_, window, _| window.remove_window());
    hall.look.draw();
    assert_eq!(windows(&hall.look), 1);
}

#[gpui_kit::test]
async fn the_talk_follows_the_file(cx: &mut TestAppContext) {
    let mut hall = Hall::begin(9, cx).await;
    hall.keys(Part::Audience, "end");
    assert_eq!(hall.slide(), 8);
    hall.look.tree.write("paper.pdf", &pdf(4));
    hall.look.wait(DocumentView::is_settled);
    for _ in 0..500 {
        if hall.read(|talk| talk.show.count()) == 4 {
            break;
        }
        hall.wait();
    }
    assert_eq!(hall.slide(), 3);
}
