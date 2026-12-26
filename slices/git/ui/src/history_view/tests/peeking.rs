//! The card about the commit that the pointer rests on.

use std::time::{Duration, Instant};

use gpui_kit::{Point, px};

use super::*;

const SUBJECT: &str = "About the commit ";

impl Setup {
    fn move_to(&self, place: Point<Pixels>, cx: &mut TestAppContext) {
        let mut mouse = VisualTestContext::from_window(self.window, cx);
        mouse.simulate_mouse_move(place, None, Modifiers::default());
        self.draw(cx);
    }

    fn row(&self, label: &str, cx: &mut TestAppContext) -> gpui_kit::Bounds<Pixels> {
        let mut window = VisualTestContext::from_window(self.window, cx);
        window.update(|window, cx| {
            window.draw(cx).clear(cx);
            let rows = window.find_all_by_role(Role::ListBoxOption);
            let mut rows = rows.iter();
            let is_it = |label_there: Option<&str>| {
                label_there.is_some_and(|there| there.starts_with(label))
            };
            rows.find(|row| is_it(row.label())).unwrap().bounds()
        })
    }

    /// The commit of the card.
    fn card(&self, cx: &mut TestAppContext) -> Option<String> {
        let cards = self.labels(Role::Tooltip, cx);
        let card = cards.iter().find_map(|label| label.strip_prefix(SUBJECT));
        card.map(ToOwned::to_owned)
    }

    /// Waits for git as well, whose threads the clock of the test does not know.
    fn wait_for_card(&self, subject: &str, cx: &mut TestAppContext) {
        let start = Instant::now();
        let is_read = |cx: &TestAppContext| {
            self.view.read_with(cx, |view, _| {
                let card = view.peeking.shown.as_ref();
                card.is_some_and(|card| card.is_read)
            })
        };
        while self.card(cx).as_deref() != Some(subject) || !is_read(cx) {
            assert!(start.elapsed() < Duration::from_secs(20), "no {subject}");
            cx.executor().advance_clock(Duration::from_millis(50));
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

fn message_repo() -> Repo {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    repo.write("a", "two\nthree\n");
    repo.commit("Second\n\nWhy it was done.");
    repo
}

#[gpui_kit::test]
async fn a_card_tells_about_the_commit_below_the_pointer(cx: &mut TestAppContext) {
    let setup = Setup::new(message_repo(), cx).await;
    let second = setup.row("Second", cx).center();
    setup.move_to(second, cx);
    // Only passing by.
    cx.executor().advance_clock(Duration::from_millis(100));
    assert_eq!(setup.card(cx), None);
    setup.wait_for_card("Second", cx);
    setup.view.read_with(cx, |view, _| {
        let card = view.peeking.shown.as_ref().unwrap();
        assert_eq!(card.message.as_ref().unwrap().text, "Why it was done.");
    });
    let numbers = "1 file, 2 added, 1 removed".to_owned();
    assert!(setup.labels(Role::Status, cx).contains(&numbers));

    let first = setup.row("First", cx).center();
    setup.move_to(first, cx);
    setup.wait_for_card("First", cx);

    // A click opens the commit, and the card would lie on it.
    setup.click(Role::ListBoxOption, "First", 1, cx);
    assert_eq!(setup.card(cx), None);
}

#[gpui_kit::test]
async fn the_card_goes_with_the_pointer(cx: &mut TestAppContext) {
    let setup = Setup::new(message_repo(), cx).await;
    let row = setup.row("Second", cx).center();
    setup.move_to(row, cx);
    setup.wait_for_card("Second", cx);
    let mut window = VisualTestContext::from_window(setup.window, cx);
    let card = window.update(|window, cx| {
        window.draw(cx).clear(cx);
        window
            .find_by_label(&format!("{SUBJECT}Second"))
            .bounds()
            .center()
    });
    // On the card, it stays.
    setup.move_to(card, cx);
    cx.executor().advance_clock(Duration::from_secs(5));
    assert_eq!(setup.card(cx).as_deref(), Some("Second"));
    // Into the search, which belongs to no commit.
    setup.move_to(gpui_kit::point(px(30.0), px(10.0)), cx);
    cx.executor().advance_clock(Duration::from_secs(1));
    assert_eq!(setup.card(cx), None);
}
