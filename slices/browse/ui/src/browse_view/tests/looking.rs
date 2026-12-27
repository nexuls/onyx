//! Tests of what the quick preview hears from a folder.

use super::*;

#[gpui_kit::test]
async fn space_asks_for_a_look_unless_it_is_part_of_a_name(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "my dog = 1", "my cat = 1"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["a", "my cat", "my dog"]);
    let events = screen.events();
    screen.keys("space");
    assert!(events.is_empty(), "nothing is chosen");
    screen.keys("home space");
    assert_eq!(events.try_recv(), Ok(BrowseEvent::LookWanted));

    for letter in ["m", "y", "space", "d"] {
        screen.keys(letter);
    }
    assert!(events.is_empty(), "somebody types a name");
    let name = screen.read(|view| view.in_question().map(|row| row.name.display().to_string()));
    assert_eq!(name.as_deref(), Some("my dog"));
}

#[gpui_kit::test]
async fn files_and_folders_open_behind(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "d/"]);
    let mut screen = Screen::open(tree.path(), cx).await;
    screen.wait_for_names(&["d", "a"]);
    let events = screen.events();
    screen.keys("home");
    screen.keys(main_key!("enter"));
    let folder = BrowseEvent::NewTabWanted(path(&tree, "d"));
    assert_eq!(events.try_recv(), Ok(folder));
    screen.keys("end");
    screen.keys(main_key!("enter"));
    let file = BrowseEvent::FileOpenedBehind(path(&tree, "a"));
    assert_eq!(events.try_recv(), Ok(file));
}
