//! Tests of the line at the bottom of the window.

use onyx_testkit::Repo;

use super::git::{click, wait_for_label};
use super::transfers::press;
use super::*;

/// The parts that say something, from left to right.
fn told(window: AnyWindowHandle, cx: &mut TestAppContext) -> Vec<(&'static str, String)> {
    let parts = [
        "Status",
        "Permissions",
        "Indentation",
        "Encoding",
        "Line endings",
        "Changes",
    ];
    cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        let told = parts.into_iter().filter_map(|label| {
            let part = window.try_find_by_label(label)?;
            let value = part.value()?.to_owned();
            Some((label, value, part.bounds().left()))
        });
        let mut told: Vec<_> = told.filter(|(_, value, _)| !value.is_empty()).collect();
        told.sort_by_key(|(_, _, left)| *left);
        told.into_iter()
            .map(|(label, value, _)| (label, value))
            .collect()
    })
    .unwrap()
}

#[gpui_kit::test]
async fn it_tells_about_whatever_is_in_front(cx: &mut TestAppContext) {
    let repo = Repo::new();
    repo.write("a.rs", "fn main() {\n\tfoo();\n}\n");
    repo.commit("First");
    repo.write("b", "12\n");
    let (window, shell) = open(repo.path(), cx).await;
    wait_for_status(&shell, "2 items, 1 hidden", cx);
    wait_for_label(window, "Branch: main", cx);
    wait_for_label(window, "1 file changed", cx);
    let status = |words: &str| ("Status", words.to_owned());
    assert_eq!(told(window, cx), [status("2 items, 1 hidden")]);

    press(window, "down", cx);
    wait_for_status(&shell, "1 item selected, 22 bytes", cx);
    let told_now = told(window, cx);
    assert_eq!(told_now[0], status("1 item selected, 22 bytes"));
    if cfg!(unix) {
        assert_eq!((told_now[1].0, told_now[1].1.len()), ("Permissions", 9));
    }

    // A text says how it is stored, and where the cursor is.
    press(window, "enter", cx);
    wait_for_label(window, "Ln 1, Col 1", cx);
    let text = |saved: &str| {
        let parts = [
            ("Indentation", "Tabs"),
            ("Encoding", "UTF-8"),
            ("Line endings", "LF"),
            ("Changes", saved),
        ];
        parts.map(|(label, value)| (label, value.to_owned()))
    };
    assert_eq!(told(window, cx), text("Saved"));
    press(window, "down x", cx);
    wait_for_label(window, "Ln 2, Col 2", cx);
    assert_eq!(told(window, cx), text("Not saved"));
    click(window, "Ln 2, Col 2", cx);
    press(window, "3 enter", cx);
    wait_for_label(window, "Ln 3, Col 1", cx);
    click(window, "Notifications", cx);
    wait_for_label(window, "List of notifications", cx);
    // The keys are in the text again.
    press(window, "escape y", cx);
    wait_for_label(window, "Ln 3, Col 2", cx);
}
