//! Tests of throwing changes away: git, the trash and undo together.

use onyx_testkit::Repo;

use super::git::{click, wait_for_label, wait_until};
use super::transfers::press;
use super::*;

/// Three files that are not as they were, one of them with something staged.
fn repo() -> Repo {
    let repo = Repo::new();
    // The tests have their trash in there.
    repo.write(".git/info/exclude", ".trash\n");
    repo.write("x", "one\n");
    repo.write("in/gone", "one\n");
    repo.commit("First");
    repo.write("x", "two\n");
    repo.git(&["add", "x"]);
    repo.write("x", "three\n");
    repo.write("new", "one\n");
    repo.remove("in");
    repo
}

fn read(repo: &Repo, name: &str) -> Option<String> {
    std::fs::read_to_string(repo.at(name)).ok()
}

const CHANGED: &str = "MM x\n D in/gone\n?? new\n";

/// Waits until git says this about the files, in any order.
#[track_caller]
fn wait_for_files(repo: &Repo, wanted: &str, cx: &mut TestAppContext) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        let status = String::from_utf8(repo.git(&["status", "--porcelain"])).unwrap();
        let sorted = |text: &str| {
            let mut lines: Vec<_> = text.lines().map(ToOwned::to_owned).collect();
            lines.sort();
            lines
        };
        if sorted(&status) == sorted(wanted) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "{status}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[gpui_kit::test]
async fn changes_go_to_the_trash_and_come_back(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _shell) = open(repo.path(), cx).await;
    press(window, main_key!("alt-g"), cx);
    wait_for_label(window, "x, changed", cx);
    click(window, "Discard all changes", cx);
    // What is staged stays, and is what the file has now.
    wait_for_files(&repo, "M  x\n", cx);
    assert_eq!(read(&repo, "x").unwrap(), "two\n");
    assert_eq!(read(&repo, ".trash/files/x").unwrap(), "three\n");
    assert_eq!(read(&repo, ".trash/files/new").unwrap(), "one\n");
    wait_for_label(window, "Discarded the changes of 3 items", cx);

    click(window, "Undo", cx);
    wait_for_files(&repo, CHANGED, cx);
    assert_eq!(read(&repo, "x").unwrap(), "three\n");
    assert_eq!(read(&repo, "new").unwrap(), "one\n");

    // The same with keys, for one file.
    click(window, "new, not under version control", cx);
    press(window, "delete", cx);
    wait_for_files(&repo, "MM x\n D in/gone\n", cx);
    wait_for_label(window, "Discarded the changes of “new”", cx);
    press(window, main_key!("z"), cx);
    wait_for_files(&repo, CHANGED, cx);

    // Also if no file is left in the list.
    repo.git(&["reset", "--quiet"]);
    wait_for_files(&repo, " M x\n D in/gone\n?? new\n", cx);
    // Nothing is staged any more, so the list moves up, and a click could miss it.
    wait_until("list without staged files", cx, |cx| {
        let staged = cx.update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.try_find_by_label("Take all back").is_some()
        });
        !staged.unwrap()
    });
    click(window, "new, not under version control", cx);
    click(window, "Discard all changes", cx);
    wait_for_files(&repo, "", cx);
    wait_for_label(window, "Nothing has changed.", cx);
    press(window, main_key!("z"), cx);
    wait_for_files(&repo, " M x\n D in/gone\n?? new\n", cx);
}

#[gpui_kit::test]
async fn without_a_trash_changes_stay(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write(".trash/files", "in the way");
    let (window, _shell) = open(repo.path(), cx).await;
    press(window, main_key!("alt-g"), cx);
    click(window, "Discard the changes of x", cx);
    click(window, "Discard for good…", cx);
    wait_for_label(window, "Discard the changes of “x” for good?", cx);
    assert_eq!(read(&repo, "x").unwrap(), "three\n");
    click(window, "Discard for good", cx);
    wait_for_files(&repo, "M  x\n D in/gone\n?? new\n", cx);
    assert_eq!(read(&repo, "x").unwrap(), "two\n");
}
