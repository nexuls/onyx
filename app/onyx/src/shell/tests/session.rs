//! Tests of what the next start brings back.

use onyx_fs::Stored as _;
use onyx_settings::General;
use onyx_workbench::Session;

use super::transfers::press;
use super::*;

/// What would be in the file now.
fn left(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Workspace<TabContent> {
    cx.run_until_parked();
    let text = cx.update(|cx| shell.read(cx).memory.read(cx).session().to_text());
    Session::parse(&text).0.tabs.unwrap()
}

#[gpui_kit::test]
async fn tabs_and_panes_come_back(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "x = 1", "y = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "3 items", cx);
    // A second tab in `docs`, and a pane beside it.
    press(window, main_key!("t"), cx);
    wait_for_status(&shell, "3 items", cx);
    press(window, "down enter", cx);
    wait_for_status(&shell, "1 item", cx);
    press(window, "f3", cx);
    wait_for_status(&shell, "1 item", cx);
    // Going up selects the folder that was left.
    press(window, "backspace", cx);
    wait_for_status(&shell, "1 item selected", cx);
    press(window, "f6", cx);

    let folders = left(&shell, cx);
    let (window, shell) = open_with(tree.path(), folders.clone(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    assert_eq!(tabs(&shell, cx).1, 1);
    // Everything in them works, also in the tab that was not on screen.
    press(window, "ctrl-tab", cx);
    wait_for_status(&shell, "3 items", cx);
    press(window, "ctrl-tab", cx);
    assert_eq!(left(&shell, cx), folders);
    press(window, "ctrl-tab", cx);
    press(window, "end", cx);
    wait_for_status(&shell, "1 item selected, 1 byte", cx);
    press(window, main_key!("w"), cx);
    assert_eq!(tabs(&shell, cx), (vec!["docs".into()], 0));
}

#[gpui_kit::test]
fn a_window_for_one_folder_leaves_the_session_alone(cx: &mut TestAppContext) {
    let tree = Tree::new(&["settings/", "docs/"]);
    let path = |name| AbsPath::parse(tree.at(name)).unwrap();
    let read = || Memory::read(Some(&path("settings")));
    let mut memory = read();
    let usual = crate::start::Start::Usual(tree.path()).tabs(&mut memory, &General::default());
    assert_eq!(usual, Workspace::new(TabContent::Folder(tree.path())));
    let two = {
        let mut folders = usual;
        folders
            .focused_mut()
            .tabs
            .open(TabContent::Folder(path("docs")));
        folders
    };
    cx.update(|cx| {
        memory.remember_tabs(two.clone(), cx);
        memory.write_now(cx)
    })
    .detach();
    cx.run_until_parked();

    let mut memory = read();
    let named = crate::start::Start::Named(path("docs")).tabs(&mut memory, &General::default());
    assert_eq!(named, Workspace::new(TabContent::Folder(path("docs"))));
    cx.update(|cx| {
        memory.remember_tabs(named, cx);
        memory.write_now(cx)
    })
    .detach();
    cx.run_until_parked();
    let left = crate::start::Start::Usual(tree.path()).tabs(&mut read(), &General::default());
    assert_eq!(left, two);
}
