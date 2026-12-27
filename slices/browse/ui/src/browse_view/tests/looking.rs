//! Tests of opening files and folders while staying here.

use super::*;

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
