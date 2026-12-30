//! Tests of a folder as a workspace, and of the way back.

use onyx_geode_ui::TreeView;

use super::editing::{has, wait_for_text};
use super::transfers::{press, press_button};
use super::*;

/// Asks the tree again and again until it says yes.
#[track_caller]
pub(super) fn wait_for_tree(
    shell: &Entity<Shell>,
    cx: &mut TestAppContext,
    wanted: impl Fn(&TreeView) -> bool,
) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        let done = cx.update(|cx| {
            let geode = shell.read(cx).geode.as_ref();
            geode.is_some_and(|geode| wanted(geode.tree.read(cx)))
        });
        if done {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "not in the tree");
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn chosen(tree: &TreeView) -> Option<AbsPath> {
    tree.chosen().map(|chosen| chosen.first().clone())
}

pub(super) fn in_geode(shell: &Entity<Shell>, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    cx.update(|cx| shell.read(cx).geode.is_some())
}

/// Presses the button that closes a folder in Geode.
pub(super) fn close(
    shell: &Entity<Shell>,
    folder: &AbsPath,
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
) {
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.close_geode(folder, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
}

pub(super) fn titles(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Vec<SharedString> {
    cx.run_until_parked();
    tabs(shell, cx).0
}

#[gpui_kit::test]
async fn a_folder_opens_in_geode_and_the_explorer_waits(cx: &mut TestAppContext) {
    let files = Tree::new(&["docs/", "docs/a.txt = 1", "z.txt = 2"]);
    let path = |name| AbsPath::parse(files.at(name)).unwrap();
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    press(window, main_key!("t"), cx);
    let before = titles(&shell, cx);

    press(window, main_key!("shift-g"), cx);
    assert!(in_geode(&shell, cx));
    assert_eq!(titles(&shell, cx), ["Start"]);
    wait_for_tree(&shell, cx, TreeView::is_settled);
    // The keys go to the tree, and the file takes the place of the start page.
    press(window, "down right", cx);
    wait_for_tree(&shell, cx, |tree| chosen(tree) == Some(path("docs")));
    let start = Instant::now();
    while cx.update(|cx| {
        let tree = shell.read(cx).geode.as_ref().unwrap().tree.read(cx);
        chosen(tree) != Some(path("docs/a.txt"))
    }) {
        press(window, "right", cx);
        assert!(start.elapsed() < Duration::from_secs(10), "not unfolded");
        std::thread::sleep(Duration::from_millis(2));
    }
    press(window, "enter", cx);
    wait_for_text(&shell, false, cx);
    assert_eq!(titles(&shell, cx), ["a.txt"]);
    // A new tab is empty, and closing the last tab leaves such a one.
    press(window, main_key!("t"), cx);
    assert_eq!(titles(&shell, cx), ["a.txt", "Start"]);
    press(window, main_key!("w"), cx);
    press(window, main_key!("w"), cx);
    assert_eq!(titles(&shell, cx), ["Start"]);
    press(window, main_key!("shift-t"), cx);
    wait_for_text(&shell, false, cx);
    let left = titles(&shell, cx);

    press(window, main_key!("shift-g"), cx);
    assert!(!in_geode(&shell, cx));
    assert_eq!(titles(&shell, cx), before);
    // Both are found as they were left.
    press(window, main_key!("shift-g"), cx);
    assert_eq!(titles(&shell, cx), left);
    wait_for_tree(&shell, cx, |tree| tree.unfolded() == [path("docs")]);
    wait_for_tree(&shell, cx, |tree| chosen(tree) == Some(path("docs/a.txt")));
}

#[gpui_kit::test]
async fn a_text_survives_a_new_name_and_the_way_back(cx: &mut TestAppContext) {
    let files = Tree::new(&["a.txt = 1"]);
    let path = |name| AbsPath::parse(files.at(name)).unwrap();
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    press(window, main_key!("shift-g"), cx);
    wait_for_tree(&shell, cx, TreeView::is_settled);
    press(window, "down enter", cx);
    wait_for_text(&shell, false, cx);
    press(window, "x", cx);
    wait_for_text(&shell, true, cx);

    press(window, "shift-f9 f2", cx);
    press(window, "b enter", cx);
    wait_for_tree(&shell, cx, |tree| chosen(tree) == Some(path("b.txt")));
    assert_eq!(titles(&shell, cx), ["b.txt"]);
    wait_for_text(&shell, true, cx);

    // Going back loses nothing, so nothing is asked. Closing asks first.
    press(window, main_key!("shift-g"), cx);
    assert!(!in_geode(&shell, cx));
    press(window, main_key!("shift-g"), cx);
    wait_for_text(&shell, true, cx);
    close(&shell, &files.path(), window, cx);
    assert!(has("Save the changes to “b.txt”?", window, cx));
    press(window, "escape", cx);
    assert!(in_geode(&shell, cx));
    close(&shell, &files.path(), window, cx);
    press_button(window, cx);
    let start = Instant::now();
    while in_geode(&shell, cx) {
        assert!(start.elapsed() < Duration::from_secs(10), "still open");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(std::fs::read_to_string(files.at("b.txt")).unwrap(), "x1");
    assert!(!files.at("a.txt").exists());
}

// Its trash would be the real one of whoever runs it.
#[cfg(target_os = "linux")]
#[gpui_kit::test]
async fn new_files_are_named_in_the_tree(cx: &mut TestAppContext) {
    let files = Tree::new(&["docs/"]);
    let path = |name| AbsPath::parse(files.at(name)).unwrap();
    let (window, shell) = open(files.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    press(window, main_key!("shift-g"), cx);
    wait_for_tree(&shell, cx, TreeView::is_settled);
    press(window, "down", cx);
    press(window, main_key!("alt-n"), cx);
    wait_for_tree(&shell, cx, TreeView::is_naming);
    press(window, "c enter", cx);
    wait_for_tree(&shell, cx, |tree| chosen(tree) == Some(path("docs/c")));
    // Two of them, one of which goes to the trash.
    press(window, main_key!("d"), cx);
    wait_for_tree(&shell, cx, |tree| {
        chosen(tree).is_some_and(|chosen| chosen != path("docs/c"))
    });
    let copy = cx.update(|cx| {
        let shell = shell.read(cx);
        chosen(shell.geode.as_ref().unwrap().tree.read(cx)).unwrap()
    });
    let trash = if cfg!(target_os = "macos") {
        "cmd-backspace"
    } else {
        "delete"
    };
    press(window, trash, cx);
    wait_for_tree(&shell, cx, |tree| chosen(tree).is_none());
    assert!(!copy.as_path().exists());
    assert!(files.at("docs/c").exists());
}
