//! Tests of the properties together with the job that changes permissions.

use std::os::unix::fs::MetadataExt as _;

use gpui_kit::{Modifiers, VisualTestContext};
use onyx_apps_ui::AppsView;

use super::super::dialog::Content;
use super::super::properties::Back;
use super::transfers::press;
use super::*;

/// Waits until everything is read.
pub(super) fn are_read(shell: &Shell, cx: &App) -> bool {
    match shell.content() {
        Some(Content::Properties(view)) => view.read(cx).is_ready(cx),
        Some(
            Content::Settings(_)
            | Content::Trash(_)
            | Content::Apps(_)
            | Content::QuickPreview(..)
            | Content::Closing(_)
            | Content::Trust(_)
            | Content::Doubt(_)
            | Content::Unlock(_)
            | Content::Archive(_)
            | Content::Compress(_),
        )
        | None => false,
    }
}

#[track_caller]
fn wait(shell: &Entity<Shell>, cx: &mut TestAppContext, ready: impl Fn(&Shell, &App) -> bool) {
    let start = Instant::now();
    while !cx.update(|cx| ready(shell.read(cx), cx)) {
        cx.run_until_parked();
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "it did not happen"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn click(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) {
    let mut mouse = VisualTestContext::from_window(window, cx);
    let place = mouse.update(|window, cx| {
        window.draw(cx).clear(cx);
        // The panel beside the files has the same tabs, and is drawn first.
        let shade = window.viewport_size().center().x;
        let mut found = window.find_all_by_label(label);
        found.sort_by_key(|it| (it.bounds().center().x - shade).abs());
        found.first().unwrap().bounds().center()
    });
    mouse.simulate_click(place, Modifiers::default());
    mouse.run_until_parked();
}

fn about(shell: &Shell, cx: &App) -> Vec<AbsPath> {
    match shell.content() {
        Some(Content::Properties(view)) => view.read(cx).items().iter().cloned().collect(),
        _ => Vec::new(),
    }
}

#[gpui_kit::test]
async fn permissions_are_changed_and_put_back(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 2"]);
    tree.chmod("a", 0o640);
    tree.chmod("b", 0o600);
    let mode = |name| std::fs::metadata(tree.at(name)).unwrap().mode() & 0o777;
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);

    // Nothing is chosen, so it is about the folder.
    press(window, "alt-enter", cx);
    wait(&shell, cx, are_read);
    assert_eq!(cx.update(|cx| about(shell.read(cx), cx)), [tree.path()]);
    press(window, "escape", cx);
    assert!(cx.update(|cx| shell.read(cx).content().is_none()));

    press(window, main_key!("a"), cx);
    press(window, "alt-enter", cx);
    wait(&shell, cx, are_read);
    assert_eq!(cx.update(|cx| about(shell.read(cx), cx).len()), 2);
    click(window, "Permissions", cx);
    click(window, "Files: Everyone else can read", cx);
    click(window, "OK", cx);
    let changed = |shell: &Shell, cx: &App| !shell.transfers.read(cx).is_busy();
    wait(&shell, cx, changed);
    assert_eq!([mode("a"), mode("b")], [0o644, 0o604]);

    assert!(cx.update(|cx| shell.read(cx).content().is_none()));
    press(window, main_key!("z"), cx);
    wait(&shell, cx, changed);
    assert_eq!([mode("a"), mode("b")], [0o640, 0o600]);
}

#[gpui_kit::test]
async fn the_choice_of_a_usual_app_comes_back(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    let file = AbsPath::parse(tree.at("a")).unwrap();
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            let files = onyx_core::NonEmpty::one(file.clone());
            shell.show_apps(
                files,
                onyx_apps_ui::Purpose::MakeUsual,
                Back::ToTheDialog,
                window,
                cx,
            );
        });
    })
    .unwrap();
    let ready = |view: &Entity<AppsView>, cx: &App| view.read(cx).is_ready();
    wait(
        &shell,
        cx,
        |shell, cx| matches!(shell.content(), Some(Content::Apps(view)) if ready(view, cx)),
    );
    // Below Onyx itself.
    press(window, "down enter", cx);
    // The made-up system has no list of choices, which is said, and the file is shown.
    wait(&shell, cx, are_read);
    assert_eq!(cx.update(|cx| about(shell.read(cx), cx)), [file]);
    cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        let title = "Text Editor did not become the usual app";
        assert!(window.try_find_by_label(title).is_some());
    })
    .unwrap();
}
