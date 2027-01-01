//! Tests of choosing files for another program.

use onyx_browse::{Habits, Kinds, Opening};
use onyx_ui::change_settings;

use super::*;

async fn open<'a>(tree: &Tree, picking: Picking, cx: &'a mut TestAppContext) -> Screen<'a> {
    let screen = Screen::open(tree.path(), cx).await;
    let view = screen.view.clone();
    screen
        .cx
        .update(|cx| view.update(cx, |view, cx| view.pick(picking, cx)));
    screen
}

fn chosen(screen: &mut Screen) -> usize {
    screen.read(|view| view.selection.count())
}

#[gpui_kit::test]
async fn only_as_many_as_wanted_can_be_chosen(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1", "c = 1"]);
    let mut screen = open(&tree, Picking::File, cx).await;
    screen.wait_for_names(&["a", "b", "c"]);
    screen.click("a", MouseButton::Left, Modifiers::default(), 1);
    screen.click("c", MouseButton::Left, Modifiers::shift(), 1);
    assert_eq!(chosen(&mut screen), 1);
    screen.keys("shift-up");
    screen.keys(main_key!("a"));
    assert_eq!(chosen(&mut screen), 1);

    let mut screen = open(&tree, Picking::Files, cx).await;
    screen.wait_for_names(&["a", "b", "c"]);
    screen.keys(main_key!("a"));
    assert_eq!(chosen(&mut screen), 3);
}

#[gpui_kit::test]
async fn nothing_is_renamed_and_one_click_opens_no_file(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "docs/", "docs/b = 1"]);
    let mut screen = open(&tree, Picking::File, cx).await;
    screen.cx.update(|cx| {
        change_settings(cx, |habits: &mut Habits| {
            habits.opening = Opening::SingleClick;
        });
    });
    screen.wait_for_names(&["docs", "a"]);
    let events = screen.events();
    screen.click("a", MouseButton::Left, Modifiers::default(), 1);
    screen.keys("f2");
    assert!(!screen.read(BrowseView::is_naming));
    assert!(events.is_empty());
    screen.click("a", MouseButton::Left, Modifiers::default(), 2);
    let file = AbsPath::parse(tree.at("a")).unwrap();
    assert_eq!(events.try_recv(), Ok(BrowseEvent::FileOpened(file)));
    screen.click("docs", MouseButton::Left, Modifiers::default(), 1);
    screen.wait_for_names(&["b"]);
}

#[gpui_kit::test]
async fn folders_stay_when_only_some_files_are_shown(cx: &mut TestAppContext) {
    let tree = Tree::new(&[
        "a.png = 1",
        "b.txt = 1",
        "docs/",
        "docs/c.txt = 1",
        "docs/d.png = 1",
    ]);
    let mut screen = open(&tree, Picking::File, cx).await;
    let view = screen.view.clone();
    screen.cx.update(|cx| {
        let kinds = Kinds::only(|name| name.display().to_string().contains("png"));
        view.update(cx, |view, cx| view.show_only(kinds, cx));
    });
    screen.wait_for_names(&["docs", "a.png"]);
    screen.keys("home enter");
    screen.wait_for_names(&["d.png"]);
}
