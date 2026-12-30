//! Tests of documents beside the files, on the card and in a tab.

use onyx_preview::testing::{FakeOffice, pdf, read_here, set_office, slides};

use super::*;
use crate::shell::dialog::Content;

fn tree() -> Tree {
    read_here();
    let tree = Tree::new(&["a = hello"]);
    tree.write("paper.pdf", &pdf(9));
    tree
}

#[gpui_kit::test]
async fn letters_in_the_field_of_a_document_are_no_commands(cx: &mut TestAppContext) {
    let tree = tree();
    let mut look = Look::at(&tree, "2 items", cx).await;
    look.keys("end");
    look.wait_until_shows("Page 1");
    // The keys are still with the files.
    look.keys("up");
    look.wait_until_shows("Text tools");
    look.keys("down");
    look.wait_until_shows("Page 1");
    let find = look.center("Find");
    look.click(find, 1);
    look.keys("1");
    assert!(look.shows("Find in the document"));
    look.keys("escape");
    assert!(!look.shows("Find in the document") && look.shows("Page 1"));
    // And back with the files.
    look.keys("escape up");
    look.wait_until_shows("Text tools");
}

#[gpui_kit::test]
async fn a_document_opens_on_the_card_and_in_a_tab(cx: &mut TestAppContext) {
    let tree = tree();
    let mut look = Look::at(&tree, "2 items", cx).await;
    look.keys("end space");
    look.wait_until_shows("Quick preview");
    look.wait_until_shows("Page 1");
    // The page beside the files has that name as well.
    let start = Instant::now();
    while !look.cx.update(|cx| match look.shell.read(cx).content() {
        Some(Content::QuickPreview(_, reader)) => reader.read(cx).is_settled(cx),
        _ => false,
    }) {
        assert!(start.elapsed() < Duration::from_secs(10), "no card");
        std::thread::sleep(Duration::from_millis(2));
        look.pass(10);
    }
    // Without a click, the keys of the card reach the document.
    look.keys("ctrl-f 0");
    assert!(look.shows("Find in the document"));
    look.keys("escape escape");
    look.wait_until_shows("paper.pdf");
    look.keys("space");
    look.pass(50);
    look.keys("enter");
    look.wait_until_shows("Viewer");
    look.wait_until_shows("Page 1");
    assert_eq!(look.tabs()[1], "paper.pdf");
    assert!(!look.shows("Next file"));
    look.keys("ctrl-g 9 enter");
    look.wait_until_shows("Page 9");
}

#[gpui_kit::test]
async fn slides_are_made_when_asked_beside_the_files_and_at_once_elsewhere(
    cx: &mut TestAppContext,
) {
    read_here();
    let tree = Tree::new(&["a = hello"]);
    tree.write_bytes("talk.odp", &slides(&["", "", ""]));
    set_office(tree.path().as_path(), FakeOffice::Makes(pdf(3)));
    let mut look = Look::at(&tree, "2 items", cx).await;
    look.keys("end");
    look.wait_until_shows("Show its pages");
    let make = look.center("Show its pages");
    look.click(make, 1);
    look.wait_until_shows("Page 1");
    look.keys("up");
    look.wait_until_shows("Text tools");
    // On the card nobody has to ask.
    look.keys("down space");
    look.wait_until_shows("Quick preview");
    look.wait_until_shows("Page 1");
    look.keys("enter");
    look.wait_until_shows("Viewer");
    look.wait_until_shows("Page 1");
    assert_eq!(look.tabs()[1], "talk.odp");
}

#[gpui_kit::test]
async fn without_libreoffice_another_app_is_offered(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = hello"]);
    tree.write_bytes("talk.odp", &slides(&[""]));
    set_office(tree.path().as_path(), FakeOffice::Missing);
    let mut look = Look::at(&tree, "2 items", cx).await;
    look.keys("end");
    look.wait_until_shows("Install LibreOffice to see the pages of this document here.");
    assert!(!look.shows("Show its pages"));
    assert_eq!(look.shows("Open with…"), onyx_apps::CAN_BE_LISTED);
}
