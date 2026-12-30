//! Tests of the tabs with commits, changes and whole repositories.

use gpui_kit::{Modifiers, MouseButton, VisualTestContext, px};
use onyx_fs::Stored as _;
use onyx_git::{Area, Looks, RepoPath};
use onyx_git_ui::{Choice, RepositoryEvent, RepositoryPage};
use onyx_testkit::Repo;
use onyx_ui::ActiveSettings as _;
use onyx_workbench::{Session, SidePart};

use super::geode::{titles, wait_for_tree};
use super::transfers::press;
use super::*;
use crate::tab::TabView;

fn repo() -> Repo {
    let repo = Repo::new();
    repo.write("docs/a", "one\n");
    repo.write("x", "one\n");
    repo.commit("First");
    repo.write("x", "two\n");
    repo
}

#[track_caller]
pub(super) fn wait_until(what: &str, cx: &mut TestAppContext, done: impl Fn(&mut App) -> bool) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if cx.update(&done) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "no {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Waits until something with this label is on screen.
#[track_caller]
pub(super) fn wait_for_label(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) {
    wait_until(label, cx, |cx| {
        let found = cx.update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
            // Two parts of a page can say the same.
            !window.find_all_by_label(label).is_empty()
        });
        found.unwrap()
    });
}

#[track_caller]
pub(super) fn click(window: AnyWindowHandle, label: &str, cx: &mut TestAppContext) {
    wait_for_label(window, label, cx);
    let mut mouse = VisualTestContext::from_window(window, cx);
    let place = mouse.update(|window, _| window.find_by_label(label).bounds().center());
    mouse.simulate_click(place, Modifiers::default());
    mouse.run_until_parked();
}

/// The repository in the current tab, once it was read.
#[track_caller]
fn repository(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Entity<RepositoryPage> {
    let current = |cx: &App| {
        let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
        let TabView::Repository(view) = tab else {
            return None;
        };
        Some(view.clone())
    };
    wait_until("repository", cx, |cx| {
        current(cx).is_some_and(|view| view.read(cx).is_settled(cx))
    });
    cx.update(|cx| current(cx).unwrap())
}

fn head(repo: &Repo) -> String {
    let id = String::from_utf8(repo.git(&["rev-parse", "HEAD"])).unwrap();
    id.trim().to_owned()
}

#[gpui_kit::test]
async fn the_branch_leads_to_the_history_and_that_to_commits(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, shell) = open(repo.path(), cx).await;
    wait_for_status(&shell, "2 items, 1 hidden", cx);
    // From a folder below, it is still the whole repository.
    press(window, "down enter", cx);
    wait_for_status(&shell, "1 item", cx);
    click(window, "Branch: main", cx);
    let view = repository(&shell, cx);
    let top = titles(&shell, cx)[1].clone();
    let root = repo.path();
    assert_eq!(root.as_path().file_name(), Some(top.as_ref().as_ref()));

    // What is chosen stands beside the list, and the keys are in the list already.
    wait_for_label(window, "x, 1 added, 1 removed", cx);
    click(window, "History", cx);
    wait_for_label(window, "docs/a, new, 1 added", cx);
    assert_eq!(tabs(&shell, cx).0.len(), 2);
    press(window, "enter", cx);
    let title = format!("{} First", &head(&repo)[..7]);
    wait_until("title", cx, |cx| {
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        let files = shell.read(cx).files.read(cx);
        files.current(cx).read(cx).label(None, cx).title == title
    });
    let all = ["docs".into(), top, SharedString::from(title)];
    assert_eq!(titles(&shell, cx), all);

    // Nothing has two tabs.
    let mut show = |event: RepositoryEvent| {
        cx.update(|cx| view.update(cx, |_, cx| cx.emit(event)));
        tabs(&shell, cx)
    };
    let id = onyx_git::CommitId::parse(head(&repo).as_bytes()).unwrap();
    assert_eq!(
        show(RepositoryEvent::Commit(id, Choice::Opened)),
        (all.to_vec(), 2)
    );
    let path = RepoPath::parse("x").unwrap();
    let change = RepositoryEvent::Change(Area::Files, path, Choice::Opened);
    assert_eq!(show(change.clone()).1, 3);
    assert_eq!(show(change).1, 3);
    press(window, "ctrl-tab", cx);
    assert_eq!(tabs(&shell, cx).1, 0);
    press(window, main_key!("alt-g"), cx);
    assert_eq!(tabs(&shell, cx).1, 1);
}

#[gpui_kit::test]
async fn tabs_of_git_come_back(cx: &mut TestAppContext) {
    let repo = repo();
    let root = repo.path();
    let mut open = Workspace::new(TabContent::Repository(root.clone()));
    let of = |id: String| TabContent::Commit {
        repository: root.clone(),
        id,
    };
    let tabs = &mut open.focused_mut().tabs;
    tabs.open(of("1".repeat(40)));
    tabs.open(of(head(&repo)));
    tabs.open(TabContent::Change {
        repository: root.clone(),
        file: AbsPath::parse(repo.at("x")).unwrap(),
    });
    tabs.open(TabContent::Changes(root.clone()));
    let text = |shell: &Entity<Shell>, cx: &mut TestAppContext| {
        cx.run_until_parked();
        cx.update(|cx| shell.read(cx).memory.read(cx).session().to_text())
    };
    let (window, shell) = open_with(root.clone(), open.clone(), cx).await;
    wait_for_label(window, "x, 1 added, 1 removed", cx);
    press(window, "ctrl-tab", cx);
    repository(&shell, cx);
    // It was dropped from the repository in the meantime.
    press(window, "ctrl-tab", cx);
    wait_for_label(window, "This commit does not exist any more.", cx);
    press(window, "ctrl-tab ctrl-tab ctrl-tab", cx);
    assert_eq!(Session::parse(&text(&shell, cx)).0.tabs.unwrap(), open);
}

#[gpui_kit::test]
async fn how_diffs_are_shown_is_remembered(cx: &mut TestAppContext) {
    let repo = repo();
    let content = Workspace::new(TabContent::Changes(repo.path()));
    let (window, _) = open_with(repo.path(), content, cx).await;
    let looks = |cx: &mut TestAppContext| cx.update(|cx| cx.settings::<Looks>());
    let before = looks(cx);
    click(window, "Side by side", cx);
    assert_ne!(looks(cx), before);
}

#[gpui_kit::test]
async fn geode_shows_the_repository_in_its_sidebar(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, shell) = open(repo.path(), cx).await;
    press(window, main_key!("shift-g"), cx);
    wait_for_tree(&shell, cx, |tree| tree.is_settled() && tree.is_versioned());
    press(window, "end", cx);
    let chosen = |cx: &mut TestAppContext| {
        shell.update(cx, |shell, cx| {
            (shell.chosen(cx).is_some(), shell.target(cx).is_some())
        })
    };
    assert_eq!(chosen(cx), (true, true));

    press(window, main_key!("alt-g"), cx);
    // What is chosen in the tree cannot be seen, so nothing may happen to it.
    assert_eq!(chosen(cx), (false, false));
    let repository = |cx: &App| shell.read(cx).geode.as_ref().unwrap().repository.clone();
    let passing = |cx: &mut TestAppContext| {
        let shown = |cx: &App| {
            let tab = shell.read(cx).files.read(cx).current(cx);
            tab.read(cx).is_passing(cx)
        };
        (titles(&shell, cx), cx.update(|cx| shown(cx)))
    };
    // One click shows a file only until the next thing is shown.
    click(window, "x, changed", cx);
    wait_for_label(window, "x, 1 added, 1 removed", cx);
    assert_eq!(passing(cx), (vec!["x".into()], true));
    click(window, "History", cx);
    wait_until("history", cx, |cx| {
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        repository(cx).read(cx).is_settled(cx)
    });
    let title = SharedString::from(format!("{} First", &head(&repo)[..7]));
    let commit = |choice| {
        let id = onyx_git::CommitId::parse(head(&repo).as_bytes()).unwrap();
        RepositoryEvent::Commit(id, choice)
    };
    let choose = |choice, cx: &mut TestAppContext| {
        let event = commit(choice);
        cx.update(|cx| repository(cx).update(cx, |_, cx| cx.emit(event)));
    };
    choose(Choice::Moved, cx);
    assert_eq!(titles(&shell, cx), ["x"]);
    choose(Choice::Pressed, cx);
    wait_for_label(window, "docs/a, new, 1 added", cx);
    assert_eq!(passing(cx), (vec![title.clone()], true));
    // The keys are still in the list, and open it to stay.
    press(window, "down enter", cx);
    assert_eq!(passing(cx), (vec![title], false));
    // The next start begins with the same part.
    let side = cx.update(|cx| {
        let geodes = &shell.read(cx).memory.read(cx).session().geodes;
        geodes.shown().unwrap().side
    });
    assert_eq!(side, SidePart::History);

    // And back with the mouse, which makes the tree work again.
    click(window, "Files", cx);
    assert_eq!(chosen(cx), (true, true));
    click(window, "Branch: main", cx);
    assert_eq!(chosen(cx), (false, false));
}

#[gpui_kit::test]
async fn the_git_view_opens_from_the_path_and_from_the_menu(cx: &mut TestAppContext) {
    const LABEL: &str = "Open Git view";
    let repo = repo();
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    let offered = cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        window.try_find_by_label(LABEL).is_some()
    });
    assert!(!offered.unwrap());
    let folder = cx.update(|cx| shell.read(cx).files.read(cx).view(cx).cloned().unwrap());
    cx.update(|cx| folder.update(cx, |view, cx| view.go_to(repo.path(), cx)));
    wait_for_status(&shell, "2 items, 1 hidden", cx);
    click(window, LABEL, cx);
    repository(&shell, cx);
    press(window, "ctrl-tab", cx);
    assert_eq!(tabs(&shell, cx).1, 0);

    // In the menu it is below a line, above "Git insight".
    let mut mouse = VisualTestContext::from_window(window, cx);
    let row = mouse.update(|window, _| window.find_by_label("x").bounds().center());
    mouse.simulate_mouse_down(row, MouseButton::Right, Modifiers::default());
    mouse.simulate_mouse_up(row, MouseButton::Right, Modifiers::default());
    mouse.run_until_parked();
    let item = mouse.update(|window, _| {
        let above = window.find_by_label("Delete for good…").bounds();
        above.center() + gpui_kit::point(px(0.0), above.size.height * 2.4)
    });
    mouse.simulate_click(item, Modifiers::default());
    wait_until("the same tab", cx, |cx| {
        let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
        matches!(tab, TabView::Repository(_))
    });
    assert_eq!(tabs(&shell, cx).0.len(), 2);
}
