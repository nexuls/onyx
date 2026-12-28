//! Tests with real files, but without a helper, so pictures have only an icon here.

use std::time::{Duration, Instant};

use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};
use onyx_preview::testing::{FakeOffice, book, pdf, read_here, set_office};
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
        if view.read_with(cx, GlanceView::is_settled) {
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
async fn another_file_takes_the_place_of_the_old_one_at_once(cx: &mut TestAppContext) {
    let tree = Tree::new(&["notes = hello", "more = hello"]);
    let (_, view) = open(cx).await;
    show(&view, &tree, "notes", Category::Other, cx);
    settle(&view, cx);
    let label = |cx: &mut TestAppContext| view.read_with(cx, |view, _| view.label());
    // A new state of the same file has no need to hide it.
    show(&view, &tree, "notes", Category::Other, cx);
    assert_eq!(label(cx), "Beginning of the text");
    show(&view, &tree, "more", Category::Other, cx);
    assert_eq!(label(cx), "Loading the preview");
    assert_eq!(settle(&view, cx), "Beginning of the text");
}

#[gpui_kit::test]
async fn an_office_document_gets_its_pages_when_they_are_wanted(cx: &mut TestAppContext) {
    read_here();
    let tree = Tree::new(&["a.pptx = PK\u{3}\u{4}"]);
    let folder = tree.path();
    let (_, view) = open(cx).await;
    // Beside the files nothing starts by itself.
    set_office(folder.as_path(), FakeOffice::Makes(pdf(2)));
    show(&view, &tree, "a.pptx", Category::Document, cx);
    assert_eq!(settle(&view, cx), "Office document");
    assert!(view.read_with(cx, GlanceView::is_drawn));

    set_office(folder.as_path(), FakeOffice::Missing);
    view.update(cx, |view, _| view.make_pages_at_once());
    show(&view, &tree, "a.pptx", Category::Document, cx);
    assert_eq!(settle(&view, cx), "Office document");

    set_office(folder.as_path(), FakeOffice::Makes(pdf(2)));
    show(&view, &tree, "a.pptx", Category::Document, cx);
    let start = Instant::now();
    while settle(&view, cx) != "Preview of the document" {
        assert!(start.elapsed() < Duration::from_secs(10), "no pages");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
async fn a_spreadsheet_that_cannot_be_read_is_shown_as_pages(cx: &mut TestAppContext) {
    read_here();
    // It has the right beginning, and nothing else.
    let tree = Tree::new(&["a.xlsx = PK\u{3}\u{4}", "a.csv = x,y"]);
    let (_, view) = open(cx).await;
    set_office(tree.path().as_path(), FakeOffice::Makes(pdf(2)));
    show(&view, &tree, "a.xlsx", Category::Document, cx);
    assert_eq!(settle(&view, cx), "Office document");
    set_office(tree.path().as_path(), FakeOffice::Missing);
    show(&view, &tree, "a.xlsx", Category::Document, cx);
    assert_eq!(settle(&view, cx), "Icon of the file");
    // The same goes for texts.
    tree.write("a.docx", "PK\u{3}\u{4}");
    show(&view, &tree, "a.docx", Category::Document, cx);
    assert_eq!(settle(&view, cx), "Icon of the file");
    show(&view, &tree, "a.csv", Category::Document, cx);
    assert_eq!(settle(&view, cx), "Table");
}

#[gpui_kit::test]
async fn there_is_a_way_back_from_pages_to_the_table(cx: &mut TestAppContext) {
    read_here();
    let tree = Tree::new(&[]);
    tree.write_bytes("a.xlsx", &book(&["Name", "1"]));
    let path = AbsPath::parse(tree.at("a.xlsx")).unwrap();
    let (_, view) = open(cx).await;
    set_office(tree.path().as_path(), FakeOffice::Makes(pdf(2)));
    show(&view, &tree, "a.xlsx", Category::Document, cx);
    assert_eq!(settle(&view, cx), "Table");
    view.update(cx, |view, cx| view.show_table_as_pages(path, cx));
    assert_eq!(settle(&view, cx), "Office document");
    // It stays so when the file changes.
    show(&view, &tree, "a.xlsx", Category::Document, cx);
    assert_eq!(settle(&view, cx), "Office document");
    view.update(cx, GlanceView::show_itself);
    assert_eq!(settle(&view, cx), "Table");
}

#[test]
fn an_error_is_a_sentence() {
    assert_eq!(sentence("the file is damaged"), "The file is damaged.");
}
