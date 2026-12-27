//! Tests with real files, but without a helper, so pictures have only an icon here.

use std::time::Instant;

use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};
use onyx_testkit::Tree;

use super::*;

async fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<GlanceView>) {
    // The files are read by a thread.
    cx.executor().allow_parking();
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            use gpui_kit::AppContext as _;
            cx.new(|_| GlanceView::new(None))
        })
    });
    opening.await.unwrap()
}

fn show(
    view: &Entity<GlanceView>,
    tree: &Tree,
    name: &str,
    kind: Category,
    cx: &mut TestAppContext,
) {
    let path = AbsPath::parse(tree.at(name)).unwrap();
    view.update(cx, |view, cx| view.show(path, kind, cx));
}

#[track_caller]
fn settle(view: &Entity<GlanceView>, cx: &mut TestAppContext) -> &'static str {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if view.read_with(cx, |view, _| view.is_settled()) {
            return view.read_with(cx, |view, _| view.label());
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no answer");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
async fn each_kind_of_file_shows_something(cx: &mut TestAppContext) {
    let tree = Tree::new(&["notes = hello", "docs/a = 1", "a.zip = PK", "a.png = no"]);
    let (_, view) = open(cx).await;
    for (name, kind, wanted) in [
        ("notes", Category::Other, "Beginning of the text"),
        ("docs", Category::Folder, "What is in the folder"),
        ("a.zip", Category::Archive, "Icon of the file"),
        ("a.png", Category::Image, "Icon of the file"),
    ] {
        show(&view, &tree, name, kind, cx);
        assert_eq!(settle(&view, cx), wanted, "{name}");
    }
}

#[gpui_kit::test]
async fn the_old_preview_stays_until_the_new_one_is_there(cx: &mut TestAppContext) {
    let tree = Tree::new(&["notes = hello", "docs/a = 1"]);
    let (_, view) = open(cx).await;
    show(&view, &tree, "notes", Category::Other, cx);
    settle(&view, cx);
    show(&view, &tree, "docs", Category::Folder, cx);
    let label = view.read_with(cx, |view, _| view.label());
    assert_eq!(label, "Beginning of the text");
    assert_eq!(settle(&view, cx), "What is in the folder");
}

#[test]
fn an_error_is_a_sentence() {
    assert_eq!(sentence("the file is damaged"), "The file is damaged.");
}
