//! Tests of what the views show of a repository.

use onyx_core::Mark;
use onyx_testkit::Repo;

use super::geode::wait_for_tree;
use super::*;

/// The branch and the marks of these entries, in the tab in front.
type Seen = (Option<SharedString>, Vec<Option<Mark>>);

fn seen(shell: &Entity<Shell>, names: &[&str], cx: &mut TestAppContext) -> Seen {
    cx.update(|cx| {
        let files = shell.read(cx).files.read(cx);
        let view = files.view(cx).unwrap().read(cx);
        let names = names.iter().map(|name| EntryName::parse(name).unwrap());
        (view.branch(), names.map(|name| view.mark(&name)).collect())
    })
}

#[track_caller]
fn wait_for_marks(
    shell: &Entity<Shell>,
    branch: Option<&'static str>,
    wanted: &[(&str, Option<Mark>)],
    cx: &mut TestAppContext,
) {
    let (names, marks): (Vec<_>, Vec<_>) = wanted.iter().copied().unzip();
    let wanted = (branch.map(SharedString::from), marks);
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        let seen = seen(shell, &names, cx);
        if seen == wanted {
            return;
        }
        let spent = start.elapsed();
        assert!(spent < Duration::from_secs(20), "{seen:?}, not {wanted:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn repo() -> Repo {
    let repo = Repo::new();
    for name in ["docs/a", "docs/b", "x"] {
        repo.write(name, "one\n");
    }
    repo.commit("First");
    repo.write("docs/a", "two\n");
    repo
}

#[gpui_kit::test]
async fn lists_and_the_tree_show_what_changed(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, shell) = open(repo.path(), cx).await;
    let inside = Some(Mark::Inside);
    wait_for_marks(&shell, Some("main"), &[("docs", inside), ("x", None)], cx);
    // Changes arrive by themselves.
    repo.write("x", "two\n");
    let changed = Some(Mark::Changed);
    wait_for_marks(&shell, Some("main"), &[("x", changed)], cx);
    // The next folder knows them, and so does a new tab.
    cx.simulate_keystrokes(window, "down enter");
    wait_for_marks(&shell, Some("main"), &[("a", changed), ("b", None)], cx);
    cx.simulate_keystrokes(window, main_key!("t"));
    wait_for_marks(&shell, Some("main"), &[("a", changed), ("b", None)], cx);

    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_geode(&repo.path(), window, cx);
        });
    })
    .unwrap();
    let file = AbsPath::parse(repo.at("docs/a")).unwrap();
    wait_for_tree(&shell, cx, |tree| {
        tree.mark(&file) == changed && tree.branch().as_deref() == Some("main")
    });
}

#[gpui_kit::test]
async fn a_new_repository_is_noticed_when_the_user_looks_again(cx: &mut TestAppContext) {
    let repo = repo();
    repo.rename(".git", "later");
    let (window, shell) = open(repo.path(), cx).await;
    wait_for_marks(&shell, None, &[("x", None)], cx);
    repo.rename("later", ".git");
    cx.simulate_keystrokes(window, "f5");
    let inside = Some(Mark::Inside);
    wait_for_marks(&shell, Some("main"), &[("docs", inside)], cx);
}

/// The promise of the plan: files are never waited for because of git.
#[cfg(unix)]
#[gpui_kit::test]
async fn a_folder_is_listed_while_git_takes_ten_seconds(cx: &mut TestAppContext) {
    let repo = repo();
    repo.script(".programs/git", "echo >> \"$0.calls\"\nexec sleep 10");
    let start = Instant::now();
    let (window, shell) = open(repo.path(), cx).await;
    wait_for_status(&shell, "2 items, 2 hidden", cx);
    while !repo.at(".programs/git.calls").exists() {
        std::thread::yield_now();
    }
    cx.simulate_keystrokes(window, "down enter");
    wait_for_status(&shell, "2 items", cx);
    cx.simulate_keystrokes(window, "backspace");
    wait_for_status(&shell, "1 item selected", cx);
    assert_eq!(seen(&shell, &["docs"], cx), (None, vec![None]));
    let spent = start.elapsed();
    assert!(spent < Duration::from_secs(9), "{spent:?}");
}
