//! Tests of the quick preview in a dialog.

use super::*;

/// The name of the file on the card.
fn on_card(dialog: &mut Dialog) -> Option<String> {
    dialog.cx.run_until_parked();
    let picker = dialog.picker.clone();
    let path = dialog.cx.update(|cx| picker.read(cx).peeked(cx))?;
    Some(path.name().unwrap().display().to_string())
}

#[gpui_kit::test]
async fn space_shows_a_file_that_enter_takes(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1", "b.png = 1", "c.txt = 1"]);
    let mut asked = question(Wanted::Files(Count::One));
    asked.filters = vec![only("Text", "*.txt")];
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("c.txt");
    dialog.press("home space");
    assert_eq!(on_card(&mut dialog).as_deref(), Some("a.txt"));
    // What the program cannot open is not on the way.
    dialog.press("right");
    assert_eq!(on_card(&mut dialog).as_deref(), Some("c.txt"));
    dialog.press("space");
    assert_eq!(on_card(&mut dialog), None);
    dialog.press("space enter");
    let chosen = dialog.answer().unwrap();
    assert_eq!(chosen.paths, paths(&tree, &["c.txt"]));
}

#[gpui_kit::test]
async fn escape_leaves_the_card_before_the_dialog(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1"]);
    let asked = question(Wanted::Files(Count::One));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("a.txt");
    dialog.press("home space escape");
    assert_eq!(on_card(&mut dialog), None);
    assert!(dialog.is_open());
    dialog.press("escape");
    assert_eq!(dialog.answer(), None);
}

#[gpui_kit::test]
async fn a_question_is_not_hidden_by_the_card(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1"]);
    let asked = question(Wanted::NewFile("new.txt".into()));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.click("a.txt");
    dialog.press("space");
    assert_eq!(on_card(&mut dialog).as_deref(), Some("a.txt"));
    dialog.press("ctrl-enter");
    dialog.wait_for("“a.txt” is already here. Replace it?");
    assert_eq!(on_card(&mut dialog), None);
    assert!(dialog.is_open());
}

#[gpui_kit::test]
async fn a_letter_in_the_name_is_no_command(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1"]);
    let asked = question(Wanted::NewFile("new.txt".into()));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("a.txt");
    dialog.press("m y space f enter");
    assert_eq!(on_card(&mut dialog), None);
    let chosen = dialog.answer().unwrap();
    assert_eq!(chosen.paths, paths(&tree, &["my f.txt"]));
}
