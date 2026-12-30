//! Tests of changing files with keys and the mouse, through the whole window.

use gpui_kit::{Modifiers, MouseButton, VisualTestContext};

use gpui_kit::{InputEvent as _, KeyUpEvent, Keystroke};

use super::*;

/// The files without the trash, which lies among them in these tests.
fn list(tree: &Tree) -> Vec<String> {
    let mut list = tree.list();
    list.retain(|line| !line.starts_with(".trash"));
    list
}

#[track_caller]
pub(super) fn wait_for_files(tree: &Tree, wanted: &[&str], cx: &mut TestAppContext) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        let list = list(tree);
        if list == wanted {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{list:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn press(window: AnyWindowHandle, keys: &str, cx: &mut TestAppContext) {
    cx.simulate_keystrokes(window, keys);
    cx.run_until_parked();
}

/// Buttons act when the key is let go.
pub(super) fn press_button(window: AnyWindowHandle, cx: &mut TestAppContext) {
    press(window, "enter", cx);
    let keystroke = Keystroke::parse("enter").unwrap();
    let up = KeyUpEvent { keystroke }.to_platform_input();
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(up, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
async fn files_travel_between_folders(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "a.txt = 1", "b.txt = 2"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "3 items", cx);

    press(window, "end shift-up", cx);
    press(window, main_key!("x"), cx);
    press(window, "home enter", cx);
    wait_for_status(&shell, "0 items", cx);
    press(window, main_key!("v"), cx);
    wait_for_files(&tree, &["docs/", "docs/a.txt = 1", "docs/b.txt = 2"], cx);
    // What was pasted is chosen, ready for the next command.
    wait_for_status(&shell, "2 items selected, 2 bytes", cx);

    press(window, main_key!("z"), cx);
    wait_for_files(&tree, &["a.txt = 1", "b.txt = 2", "docs/"], cx);
    // It can be done again once the job has ended, a moment after the files are back.
    let start = Instant::now();
    while cx.update(|cx| shell.read(cx).transfers.read(cx).is_busy()) {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(10), "still busy");
        std::thread::sleep(Duration::from_millis(2));
    }
    press(window, main_key!("shift-z"), cx);
    wait_for_files(&tree, &["docs/", "docs/a.txt = 1", "docs/b.txt = 2"], cx);
}

#[cfg(unix)]
#[gpui_kit::test]
async fn links_are_made_beside_files_and_elsewhere(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    press(window, "end", cx);
    press(window, main_key!("shift-l"), cx);
    let wait_for_link = |link, cx: &mut TestAppContext| {
        let start = Instant::now();
        while std::fs::read_link(tree.at(link)).ok() != Some(tree.at("a")) {
            cx.run_until_parked();
            assert!(start.elapsed() < Duration::from_secs(10), "{link}");
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    wait_for_link("Link to a", cx);
    // It is chosen a moment later, which must not come between the next keys.
    let link = AbsPath::parse(tree.at("Link to a")).unwrap();
    let start = Instant::now();
    while cx.update(|cx| {
        let view = shell.read(cx).files.read(cx).view(cx).unwrap().read(cx);
        view.chosen().is_none_or(|chosen| *chosen.first() != link)
    }) {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(10), "not chosen");
        std::thread::sleep(Duration::from_millis(2));
    }

    // Files that were cut stay, and can be pasted after that.
    press(window, "home down", cx);
    press(window, main_key!("x"), cx);
    press(window, "home enter", cx);
    wait_for_status(&shell, "0 items", cx);
    press(window, main_key!("shift-v"), cx);
    wait_for_link("docs/a", cx);
    // Selected as soon as it is there.
    wait_for_status(&shell, "1 item selected, 1 byte", cx);
    press(window, main_key!("z"), cx);
    wait_for_status(&shell, "0 items", cx);
    press(window, main_key!("v"), cx);
    wait_for_status(&shell, "1 item selected, 1 byte", cx);
    assert!(!tree.at("a").exists());
}

#[gpui_kit::test]
async fn a_new_folder_gets_its_name_at_once(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    press(window, main_key!("shift-n"), cx);
    let start = Instant::now();
    while !cx.update(|cx| {
        shell
            .read(cx)
            .files
            .read(cx)
            .view(cx)
            .unwrap()
            .read(cx)
            .is_naming()
    }) {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(10), "no field");
        std::thread::sleep(Duration::from_millis(2));
    }
    cx.simulate_input(window, "docs");
    // Not a key for the file while its name is typed.
    press(window, "shift-delete", cx);
    assert!(!cx.update(|cx| shell.read(cx).questions.read(cx).asks()));
    press(window, "enter", cx);
    wait_for_files(&tree, &["a = 1", "docs/"], cx);
}

#[gpui_kit::test]
async fn deleting_moves_to_the_trash_and_deleting_for_good_asks(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 2"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    let (trash, delete) = if cfg!(target_os = "macos") {
        ("cmd-backspace", "cmd-alt-backspace")
    } else {
        ("delete", "shift-delete")
    };
    press(window, "down", cx);
    press(window, trash, cx);
    wait_for_files(&tree, &["b = 2"], cx);
    assert!(tree.at(".trash/files/a").exists());

    wait_for_status(&shell, "1 item, 1 hidden", cx);
    press(window, "down", cx);
    press(window, delete, cx);
    assert!(cx.update(|cx| shell.read(cx).questions.read(cx).asks()));
    // Commands for what lies below have to wait.
    press(window, main_key!("t"), cx);
    assert_eq!(tabs(&shell, cx).0.len(), 1);
    press(window, "escape", cx);
    assert!(!cx.update(|cx| shell.read(cx).questions.read(cx).asks()));
    assert_eq!(list(&tree), ["b = 2"]);
    // The keys are back in the list.
    press(window, main_key!("d"), cx);
    wait_for_files(&tree, &["b (2) = 2", "b = 2"], cx);
}

#[gpui_kit::test]
async fn the_menu_acts_on_the_file_below_the_pointer(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 2"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    let mut screen = VisualTestContext::from_window(window, cx);
    let place = |label: &str, screen: &mut VisualTestContext| {
        screen.update(|window, _| window.find_by_label(label).bounds().center())
    };
    let row = place("b", &mut screen);
    screen.simulate_mouse_down(row, MouseButton::Right, Modifiers::default());
    screen.simulate_mouse_up(row, MouseButton::Right, Modifiers::default());
    screen.run_until_parked();
    let item = place("Move to the trash", &mut screen);
    screen.simulate_click(item, Modifiers::default());
    wait_for_files(&tree, &["a = 1"], cx);
}
