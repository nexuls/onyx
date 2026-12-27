//! Tests of documents beside the files, on the card and in a tab.

use onyx_preview::testing::{pdf, read_here};

use super::*;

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
