//! Tests of the field for a new name, and of what the menu is about.

use gpui_kit::component::menu::PopupMenuItem;
use onyx_core::{NameRules, NewName};

use super::*;

fn type_text(screen: &mut Screen<'_>, text: &str) {
    let window = screen
        .cx
        .update_window(screen.window, |_, window, cx| window.focused(cx).is_some());
    assert!(window.unwrap());
    screen.cx.simulate_input(screen.window, text);
    screen.cx.run_until_parked();
}

fn renamed(tree: &Tree, old: &str, new: &str) -> BrowseEvent {
    BrowseEvent::RenameWanted {
        item: path(tree, old),
        name: NewName::parse(new, NameRules::Unix).unwrap(),
    }
}

#[gpui_kit::test]
async fn a_new_name_keeps_the_extension(cx: &mut TestAppContext) {
    let tree = Tree::new(&["old.txt = 1", "taken.txt = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["old.txt", "taken.txt"]);
    let events = screen.events();

    screen.keys("down f2");
    type_text(&mut screen, "taken");
    screen.keys("enter");
    // The name is taken, so the field stays and says so.
    assert!(events.try_recv().is_err());
    let problem = screen.read(BrowseView::name_problem).unwrap();
    assert_eq!(problem, "“taken.txt” is already here");

    type_text(&mut screen, "2");
    screen.keys("enter");
    assert_eq!(
        events.try_recv(),
        Ok(renamed(&tree, "old.txt", "taken2.txt"))
    );
    // The keys are back in the list, and the new name is chosen when it comes.
    tree.rename("old.txt", "taken2.txt");
    screen.wait("the new name", |view| {
        cursor(view).as_deref() == Some("taken2.txt")
    });
}

#[gpui_kit::test]
async fn a_name_can_be_given_up(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a", "b"]);
    let events = screen.events();

    screen.keys("down f2");
    type_text(&mut screen, "x");
    // Keys that the field does not use must not move the selection.
    screen.keys("pagedown escape");
    assert!(events.try_recv().is_err());
    assert_eq!(screen.read(cursor).as_deref(), Some("a"));
    // The first Escape gave up the name only.
    assert_eq!(screen.read(|view| view.selection.count()), 1);
    screen.keys("f2 enter");
    assert!(events.try_recv().is_err(), "nothing was typed");
}

#[gpui_kit::test]
async fn a_click_elsewhere_accepts_the_name(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a", "b"]);
    let events = screen.events();
    // Only an active window notices that the focus moves.
    let window = screen.window;
    let active = screen
        .cx
        .update_window(window, |_, window, _| window.activate_window());
    active.unwrap();
    screen.keys("down f2");
    type_text(&mut screen, "x");
    screen.click("b", MouseButton::Left, Modifiers::default(), 1);
    assert_eq!(events.try_recv(), Ok(renamed(&tree, "a", "x")));
    assert_eq!(screen.read(cursor).as_deref(), Some("b"));
}

#[gpui_kit::test]
async fn a_new_folder_asks_for_its_name(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a"]);
    let events = screen.events();
    let new = onyx_core::EntryName::parse("New folder").unwrap();
    screen.cx.update(|cx| {
        screen
            .view
            .update(cx, |view, cx| view.rename_when_there(new, cx));
    });
    tree.write("New folder", "");
    screen.wait("the field", |view| view.naming.is_some());
    type_text(&mut screen, "docs");
    screen.keys("enter");
    assert_eq!(events.try_recv(), Ok(renamed(&tree, "New folder", "docs")));
}

#[gpui_kit::test]
async fn the_menu_is_about_what_was_pressed(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1", "c = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a", "b", "c"]);
    let (sender, menus) = async_channel::unbounded();
    screen.cx.update(|cx| {
        let view = screen.view.downgrade();
        screen.view.update(cx, |browse, _| {
            browse.set_menu(move |menu, _, cx| {
                let chosen = view.upgrade().unwrap().read(cx).chosen();
                let count = chosen.map_or(0, |chosen| chosen.iter().count());
                sender.try_send(count).unwrap();
                menu.item(PopupMenuItem::new("Something"))
            });
        });
    });
    // The menu is part of the view only after the next frame.
    screen
        .cx
        .update(|cx| screen.view.update(cx, |_, cx| cx.notify()));
    screen.cx.run_until_parked();

    let none = Modifiers::default();
    screen.click("b", MouseButton::Right, none, 1);
    assert_eq!(menus.try_recv(), Ok(1));
    assert_eq!(screen.read(cursor).as_deref(), Some("b"));
    screen.keys("escape");
    screen.keys(main_key!("a"));
    screen.click("c", MouseButton::Right, none, 1);
    assert_eq!(menus.try_recv(), Ok(3));
}
