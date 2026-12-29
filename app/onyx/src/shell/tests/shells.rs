//! Tests of terminals in tabs, with a real shell.

use super::transfers::press;
use super::*;

/// Draws, since a shell starts with the first frame, and waits for the titles.
#[track_caller]
fn wait_for_tabs(
    window: AnyWindowHandle,
    shell: &Entity<Shell>,
    wanted: &[&str],
    cx: &mut TestAppContext,
) {
    let start = Instant::now();
    loop {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        cx.run_until_parked();
        let titles = tabs(shell, cx).0;
        if titles == wanted {
            return;
        }
        let spent = start.elapsed();
        assert!(
            spent < Duration::from_secs(10),
            "{titles:?}, not {wanted:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The names of programs are known only on Linux.
#[cfg(target_os = "linux")]
#[gpui_kit::test]
async fn a_shell_starts_where_the_user_is_and_ends_when_told(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "x = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    let name = tabs(&shell, cx).0[0].clone();
    press(window, "home f4", cx);
    wait_for_tabs(window, &shell, &[&name, "docs"], cx);
    // The shell gets what Onyx would do elsewhere.
    press(window, main_key!("t"), cx);
    press(window, "f3", cx);
    assert_eq!(tabs(&shell, cx).0.len(), 2);
    press(window, "ctrl-u", cx);

    cx.simulate_input(window, "cd ..; sleep 30");
    press(window, "enter", cx);
    wait_for_tabs(window, &shell, &[&name, "sleep"], cx);
    press(window, "ctrl-shift-w", cx);
    let title = "Close “sleep” while it is running?";
    cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        assert!(window.try_find_by_label(title).is_some());
    })
    .unwrap();
    // Enter loses nothing.
    super::transfers::press_button(window, cx);
    wait_for_tabs(window, &shell, &[&name, "sleep"], cx);
    press(window, "ctrl-c", cx);
    wait_for_tabs(window, &shell, &[&name, &name], cx);
    press(window, "ctrl-d", cx);
    wait_for_tabs(window, &shell, &[&name], cx);
}

#[gpui_kit::test]
async fn leaving_the_only_shell_leaves_its_folder(cx: &mut TestAppContext) {
    let tree = Tree::new(&["x = 1", "y = 1"]);
    let only = Workspace::new(TabContent::Terminal(tree.path()));
    let (window, shell) = open_with(tree.path(), only, cx).await;
    let name = tabs(&shell, cx).0[0].clone();
    wait_for_tabs(window, &shell, &[&name], cx);
    let start = Instant::now();
    // The shell takes the keys once it has started.
    while cx.update(|cx| shell.read(cx).files.read(cx).view(cx).is_none()) {
        press(window, "ctrl-d", cx);
        wait_for_tabs(window, &shell, &[&name], cx);
        assert!(start.elapsed() < Duration::from_secs(10), "still a shell");
    }
    wait_for_status(&shell, "2 items", cx);
}
