//! Tests of the questions and cards, with real files and simulated keys.

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, InputEvent as _, KeyUpEvent, Keystroke, TestAppContext, VisualTestContext,
    WindowOptions,
};
use onyx_transfer::{Dragging, Request};
use onyx_ui::{FileDrop, Wish};

use super::*;
use crate::model::tests::Desk;

mod screenshots;
#[cfg(target_os = "linux")]
mod trash;

async fn open(desk: &mut Desk<'_>) -> (AnyWindowHandle, Entity<TransferView>) {
    let model = desk.model.clone();
    let opening = desk.cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        crate::init("List", "View", cx);
        cx.set_reduce_motion(true);
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            cx.new(|cx| TransferView::new(model, window, cx))
        })
    });
    opening.await.unwrap()
}

/// Presses a key and lets it go, which is what makes a button act.
fn press(desk: &mut Desk<'_>, window: AnyWindowHandle, key: &'static str) {
    desk.cx.simulate_keystrokes(window, key);
    let keystroke = Keystroke::parse(key).unwrap();
    let up = KeyUpEvent { keystroke }.to_platform_input();
    let sent = desk.cx.update_window(window, |_, window, cx| {
        window.dispatch_event(up, cx);
    });
    sent.unwrap();
    desk.cx.run_until_parked();
}

fn click(desk: &mut Desk<'_>, window: AnyWindowHandle, label: &str) {
    let mut cx = VisualTestContext::from_window(window, desk.cx);
    let place = cx.update(|window, _| window.find_by_label(label).bounds().center());
    cx.simulate_click(place, gpui_kit::Modifiers::default());
    desk.cx.run_until_parked();
}

fn is_shown(desk: &mut Desk<'_>, window: AnyWindowHandle, label: &str) -> bool {
    let found = desk.cx.update_window(window, |_, window, _| {
        window.try_find_by_label(label).is_some()
    });
    found.unwrap()
}

#[gpui_kit::test]
async fn enter_never_replaces_a_file(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = new", "docs/a = old"], cx);
    let (window, view) = open(&mut desk).await;
    let (items, into) = (desk.items(&["a"]), desk.path("docs"));
    desk.act(|model, cx| model.run(Request::Copy { items, into }, cx));
    desk.wait("question", |model| model.asked().is_some());
    assert!(is_shown(&mut desk, window, "“a” is already in “docs”"));
    assert!(desk.cx.update(|cx| view.read(cx).asks()));
    press(&mut desk, window, "enter");
    desk.wait("end", |model| !model.is_busy());
    assert!(!desk.cx.update(|cx| view.read(cx).asks()));
    assert_eq!(
        desk.list(),
        ["a = new", "docs/", "docs/a (2) = new", "docs/a = old"]
    );
}

#[gpui_kit::test]
async fn one_answer_can_settle_all(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1", "b = 1", "docs/a = 2", "docs/b = 2"], cx);
    let (window, _) = open(&mut desk).await;
    let (items, into) = (desk.items(&["a", "b"]), desk.path("docs"));
    desk.act(|model, cx| model.run(Request::Move { items, into }, cx));
    desk.wait("question", |model| model.asked().is_some());
    click(&mut desk, window, "Do the same for all other files");
    click(&mut desk, window, "Replace");
    desk.wait("end", |model| !model.is_busy());
    assert_eq!(desk.list(), ["docs/", "docs/a = 1", "docs/b = 1"]);
}

#[gpui_kit::test]
async fn enter_and_escape_never_delete(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1"], cx);
    let (window, _) = open(&mut desk).await;
    for key in ["enter", "escape"] {
        let items = desk.items(&["a"]);
        desk.act(|model, cx| model.delete_for_good(items, cx));
        assert!(is_shown(&mut desk, window, "Delete “a” for good?"));
        press(&mut desk, window, key);
        assert!(!is_shown(&mut desk, window, "Delete “a” for good?"));
        desk.wait("end", |model| !model.is_busy());
        assert_eq!(desk.list(), ["a = 1"], "{key}");
    }
    let items = desk.items(&["a"]);
    desk.act(|model, cx| model.delete_for_good(items, cx));
    click(&mut desk, window, "Delete for good");
    desk.wait("end", |model| !model.is_busy());
    assert_eq!(desk.list(), Vec::<String>::new());
}

#[gpui_kit::test]
async fn a_long_story_scrolls_in_its_card(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1"], cx);
    let (window, _) = open(&mut desk).await;
    let story = "one more line\n".repeat(200);
    desk.act(|model, cx| model.report("Could not do it", story, cx));
    desk.cx.run_until_parked();
    let mut cx = VisualTestContext::from_window(window, desk.cx);
    let (whole, card, words) = cx.update(|window, _| {
        let of = |label| window.find_by_label(label).bounds();
        (window.viewport_size(), of("Could not do it"), of("Details"))
    });
    assert!(card.origin.y > whole.height * 0.4, "{card:?}");
    assert!(words.size.height < whole.height * 0.5, "{words:?}");
    // The way out is in reach.
    click(&mut desk, window, "Close the notice");
    assert!(!is_shown(&mut desk, window, "Could not do it"));
}

#[gpui_kit::test]
async fn dropped_files_can_wait_for_an_answer(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["docs/", "a = 1", "b = 1"], cx);
    let (window, _) = open(&mut desk).await;
    desk.set(|settings| settings.dragging = Dragging::Ask);
    for (name, answer) in [("a", "Copy"), ("b", "Move")] {
        let files = FileDrop {
            items: desk.items(&[name]),
            wish: Wish::Usual,
        };
        let into = desk.path("docs");
        desk.act(|model, cx| model.drop_files(files, into, cx));
        desk.wait("question", |model| model.asked().is_some());
        click(&mut desk, window, answer);
        desk.wait("end", |model| !model.is_busy());
    }
    assert_eq!(desk.list(), ["a = 1", "docs/", "docs/a = 1", "docs/b = 1"]);
}
