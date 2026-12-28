//! Tests of the questions and cards, with real files and simulated keys.

use std::time::Duration;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, InputEvent as _, KeyUpEvent, Keystroke, TestAppContext, VisualTestContext,
    WindowOptions,
};
use onyx_core::{AbsPath, NonEmpty};
use onyx_transfer::{Discard, Dragging, Originals, Request, Unwanted};
use onyx_ui::{FileDrop, Wish};

use super::*;
use crate::model::tests::Desk;

mod screenshots;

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
async fn a_notice_brings_files_back_from_the_trash(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1"], cx);
    let (window, _) = open(&mut desk).await;
    let items = desk.items(&["a"]);
    desk.act(|model, cx| model.run(Request::Trash(items), cx));
    desk.wait("end", |model| !model.is_busy());
    assert_eq!(desk.list(), Vec::<String>::new());
    click(&mut desk, window, "Undo");
    desk.wait("end", |model| !model.is_busy());
    assert_eq!(desk.list(), ["a = 1"]);
}

#[gpui_kit::test]
async fn changes_are_lost_only_after_a_question(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1", "b = 2"], cx);
    let (window, _) = open(&mut desk).await;
    let discard = |desk: &mut Desk<'_>, names: &[&str]| {
        let write = |paths: &[AbsPath]| {
            for path in paths {
                let mut new = std::fs::OpenOptions::new();
                let made = new.write(true).create_new(true).open(path.as_path());
                made.map_err(|error| error.to_string())?;
            }
            Ok(())
        };
        let files = names.iter().map(|name| Unwanted::Changed(desk.path(name)));
        let files = NonEmpty::from_items(files).unwrap();
        let request = Request::Discard(Discard::new(files, Originals::new(write)));
        desk.act(|model, cx| model.run(request, cx));
        desk.wait("end", |model| !model.is_busy());
    };
    discard(&mut desk, &["a"]);
    assert_eq!(desk.list(), ["a = ", "b = 2"]);
    click(&mut desk, window, "Undo");
    desk.wait("end", |model| !model.is_busy());
    assert_eq!(desk.list(), ["a = 1", "b = 2"]);

    // Nothing can be put into the trash any more.
    desk.files.remove(".trash/files");
    desk.files.write(".trash/files", "in the way");
    discard(&mut desk, &["a", "b"]);
    assert_eq!(desk.list(), ["a = 1", "b = 2"]);
    let question = "Discard the changes of 2 items for good?";
    click(&mut desk, window, "Discard for good…");
    assert!(is_shown(&mut desk, window, question));
    press(&mut desk, window, "enter");
    assert!(!is_shown(&mut desk, window, question));
    assert_eq!(desk.list(), ["a = 1", "b = 2"]);

    discard(&mut desk, &["a", "b"]);
    click(&mut desk, window, "Discard for good…");
    click(&mut desk, window, "Discard for good");
    desk.wait("end", |model| !model.is_busy());
    assert_eq!(desk.list(), ["a = ", "b = "]);
}

/// The view over the bell, as in the window.
struct Frame(Entity<TransferView>);

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bell = self
            .0
            .update(cx, |view, cx| view.bell(cx).into_any_element());
        let frame = div().size_full().flex().items_end().justify_end();
        frame.child(bell).child(self.0.clone())
    }
}

#[gpui_kit::test]
async fn what_has_gone_can_be_read_again(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1"], cx);
    let model = desk.model.clone();
    let (_, view) = open(&mut desk).await;
    let opening = desk.cx.update(|cx| {
        cx.observe(&model, |_, cx| cx.refresh_windows()).detach();
        gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
            cx.new(|_| Frame(view))
        })
    });
    let window = opening.await.unwrap().0;
    let items = desk.items(&["a"]);
    desk.act(|model, cx| model.run(Request::Trash(items), cx));
    desk.wait("end", |model| !model.is_busy());
    desk.cx.executor().advance_clock(Duration::from_secs(10));
    desk.cx.run_until_parked();
    assert!(!is_shown(&mut desk, window, "Undo"));

    click(&mut desk, window, "Notifications, something new");
    let said = "Moved “a” to the trash";
    assert!(is_shown(&mut desk, window, said));
    press(&mut desk, window, "escape");
    assert!(!is_shown(&mut desk, window, said));
    click(&mut desk, window, "Notifications");
    click(&mut desk, window, "Clear");
    assert!(!is_shown(&mut desk, window, said));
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
async fn the_user_can_be_asked_before_the_trash(cx: &mut TestAppContext) {
    let mut desk = Desk::new(&["a = 1"], cx);
    let (window, _) = open(&mut desk).await;
    desk.set(|settings| settings.asks_before_trash = true);
    let question = "Move “a” to the trash?";
    for (key, left) in [("escape", vec!["a = 1".to_owned()]), ("enter", Vec::new())] {
        let items = desk.items(&["a"]);
        desk.act(|model, cx| model.throw_away(items, cx));
        assert!(is_shown(&mut desk, window, question));
        press(&mut desk, window, key);
        desk.wait("end", |model| !model.is_busy());
        assert_eq!(desk.list(), left, "{key}");
    }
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
