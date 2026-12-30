//! Tests that put something in the trash.
//!
//! They run on Linux only. On Windows it would be the real one of whoever runs them, and
//! nothing could be found again in it.

use std::time::Duration;

use onyx_core::{AbsPath, NonEmpty};
use onyx_transfer::{Discard, Originals, Unwanted};

use super::*;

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
