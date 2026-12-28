//! Tests of the lines at the bottom of the panes.

use gpui_kit::{Role, px};
use onyx_testkit::Repo;
use onyx_workbench::Side;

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
            // The panel beside the files has a tab with one of these names.
            let mut parts = window.find_all_by_label(label).into_iter();
            let part = parts.find(|part| part.role() == Some(Role::Status))?;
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

#[gpui_kit::test]
async fn every_pane_has_a_bar_of_its_own(cx: &mut TestAppContext) {
    let repo = Repo::new();
    repo.write("a.rs", "fn main() {}\n");
    repo.commit("First");
    let (window, shell) = open(repo.path(), cx).await;
    wait_for_label(window, "Fetch", cx);
    let split = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            shell.update(cx, |shell, cx| {
                shell.with_files(window, cx, |files, window, cx| {
                    files.split(Side::Right, window, cx);
                });
            });
        })
        .unwrap();
        cx.run_until_parked();
    };
    let bars = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let shell = shell.read(cx);
            let panes = shell.files.read(cx).workspace().read(cx).workspace();
            let bars = panes
                .panes()
                .filter(|pane| shell.bars.of(&Place::Explorer, pane.id()).is_some());
            (bars.count(), panes.count())
        })
    };
    assert_eq!(bars(cx), (1, 1));
    for count in 2..5 {
        split(cx);
        assert_eq!(bars(cx), (count, count));
    }
    let close = |window: &mut Window, cx: &mut App| {
        shell.update(cx, |shell, cx| {
            shell.with_files(window, cx, Files::close_current_tab);
        });
    };
    wait_for_status(&shell, "1 item, 1 hidden", cx);
    cx.update_window(window, |_, window, cx| close(window, cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(bars(cx), (3, 3));
}

#[gpui_kit::test]
async fn what_matters_least_goes_first(cx: &mut TestAppContext) {
    let repo = Repo::new();
    repo.write("a.rs", "fn main() {}\n");
    repo.commit("First");
    let (window, shell) = open(repo.path(), cx).await;
    wait_for_label(window, "Fetch", cx);
    wait_for_status(&shell, "1 item, 1 hidden", cx);
    press(window, "down enter", cx);
    wait_for_label(window, "Ln 1, Col 1", cx);
    let shown = |width: f32, cx: &mut TestAppContext| {
        let mut screen = gpui_kit::VisualTestContext::from_window(window, cx);
        screen.simulate_resize(gpui_kit::size(px(width), px(600.0)));
        let parts = [
            "Ln 1, Col 1",
            "Changes",
            "Branch: main",
            "0 files changed",
            "Fetch",
            "Encoding",
            "Indentation",
            "Line endings",
        ];
        screen.update(|window, cx| {
            window.draw(cx).clear(cx);
            let shown = parts.map(|part| window.try_find_by_label(part).is_some());
            // Nothing is shown without everything that matters more.
            assert!(shown.is_sorted_by(|one, next| one >= next), "{shown:?}");
            shown.into_iter().filter(|shown| *shown).count()
        })
    };
    assert_eq!(shown(1200.0, cx), 8);
    let widths = [760.0, 700.0, 640.0, 580.0, 520.0, 460.0, 400.0];
    let counts = widths.map(|width| shown(width, cx));
    assert!(counts.is_sorted_by(|one, next| one >= next), "{counts:?}");
    assert!((1..4).contains(&counts[6]), "{counts:?}");
}
