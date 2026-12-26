//! Tests of the view with real histories, simulated keys and clicks.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{
    AnyWindowHandle, Entity, Modifiers, Role, TestAppContext, VisualTestContext, WindowOptions,
};
use onyx_git::{BLOCK, Git, Look, RepoPath};
use onyx_testkit::Repo;

use super::*;

mod peeking;

struct Setup {
    repo: Repo,
    window: AnyWindowHandle,
    view: Entity<HistoryView>,
    opened: Rc<RefCell<Vec<CommitId>>>,
}

impl Setup {
    /// Shows all commits of a repository.
    async fn new(repo: Repo, cx: &mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        let opening = cx.update(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            crate::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| HistoryView::new(window, cx))
            })
        });
        let (window, view) = opening.await.unwrap();
        let opened = Rc::<RefCell<Vec<_>>>::default();
        cx.update(|cx| {
            let opened = Rc::clone(&opened);
            cx.subscribe(&view, move |_, HistoryEvent(id, choice), _| {
                if *choice == Choice::Opened {
                    opened.borrow_mut().push(id.clone());
                }
            })
            .detach();
        });
        let setup = Self {
            repo,
            window,
            view,
            opened,
        };
        let repository = setup.repository().await;
        setup.view.update(cx, |view, cx| {
            view.open(repository, HistoryOf::AllBranches, cx);
        });
        setup.settle(cx);
        let focus = setup.view.read_with(cx, Focusable::focus_handle);
        cx.update_window(setup.window, |_, window, cx| window.focus(&focus, cx))
            .unwrap();
        setup
    }

    async fn repository(&self) -> Repository {
        let git = Git::find().unwrap();
        let git = git.with_users_settings(self.repo.settings());
        let (sender, found) = async_channel::bounded(1);
        let find_git = Arc::new(move || Some(git.clone()));
        let _look = Look::start(self.repo.path(), find_git, move |found| {
            sender.send_blocking(found).unwrap();
        });
        found.recv().await.unwrap().unwrap().0
    }

    fn settle(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        while !self.view.read_with(cx, |view, _| view.is_settled()) {
            std::thread::yield_now();
            cx.run_until_parked();
        }
        self.draw(cx);
    }

    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        cx.run_until_parked();
    }

    fn press(&self, keys: &str, cx: &mut TestAppContext) {
        let mut window = VisualTestContext::from_window(self.window, cx);
        window.simulate_keystrokes(keys);
        self.settle(cx);
    }

    fn chosen(&self, cx: &TestAppContext) -> Option<String> {
        self.view.read_with(cx, |view, _| {
            let position = view.position(view.chosen()?)?;
            Some(view.commit(position)?.subject.to_string())
        })
    }

    /// The labels of everything with this role.
    fn labels(&self, role: Role, cx: &mut TestAppContext) -> Vec<String> {
        let mut window = VisualTestContext::from_window(self.window, cx);
        window.update(|window, cx| {
            window.draw(cx).clear(cx);
            let found = window.find_all_by_role(role);
            found
                .iter()
                .filter_map(|found| found.label().map(ToString::to_string))
                .collect()
        })
    }

    fn click(&self, role: Role, label: &str, times: usize, cx: &mut TestAppContext) {
        let mut mouse = VisualTestContext::from_window(self.window, cx);
        let place = mouse.update(|window, cx| {
            window.draw(cx).clear(cx);
            let found = window.find_all_by_role(role);
            let mut found = found
                .iter()
                .filter(|found| found.label().is_some_and(|found| found.starts_with(label)));
            found.next().unwrap().bounds().center()
        });
        for click_count in 1..=times {
            mouse.simulate_event(gpui_kit::MouseDownEvent {
                position: place,
                modifiers: Modifiers::default(),
                button: gpui_kit::MouseButton::Left,
                click_count,
                first_mouse: false,
            });
            mouse.simulate_event(gpui_kit::MouseUpEvent {
                position: place,
                modifiers: Modifiers::default(),
                button: gpui_kit::MouseButton::Left,
                click_count,
            });
        }
        self.settle(cx);
    }
}

/// `Commit 1` up to this number, and `Side` on a branch of its own.
fn repo(count: usize) -> Repo {
    let repo = Repo::new();
    repo.many_commits(count);
    repo.git(&["switch", "--quiet", "-c", "side", "main"]);
    repo.commit("Side");
    repo.git(&["switch", "--quiet", "main"]);
    repo
}

#[gpui_kit::test]
async fn the_keys_go_through_all_commits(cx: &mut TestAppContext) {
    let setup = Setup::new(repo(BLOCK * 2), cx).await;
    for (keys, wanted) in [
        ("down", "Side"),
        ("down", "Commit 512"),
        ("up up", "Side"),
        ("end", "Commit 1"),
        ("down", "Commit 1"),
        ("home", "Side"),
    ] {
        setup.press(keys, cx);
        assert_eq!(setup.chosen(cx).as_deref(), Some(wanted), "{keys}");
    }
    setup.press("pagedown pageup end", cx);
    let rows = setup.labels(Role::ListBoxOption, cx);
    assert!(
        rows.last()
            .unwrap()
            .starts_with("Commit 1, Ada, 1 Jan 1970"),
        "{rows:?}"
    );
    // Only what is in sight is drawn.
    assert!(rows.len() < 60, "{}", rows.len());
    setup.press("enter", cx);
    let chosen = setup.view.read_with(cx, |view, _| view.chosen().cloned());
    assert_eq!(*setup.opened.borrow(), [chosen.unwrap()]);
}

#[gpui_kit::test]
async fn a_double_click_opens_a_commit(cx: &mut TestAppContext) {
    let setup = Setup::new(repo(3), cx).await;
    setup.click(Role::ListBoxOption, "Commit 2", 1, cx);
    assert_eq!(setup.chosen(cx).as_deref(), Some("Commit 2"));
    assert_eq!(setup.opened.borrow().len(), 0);
    setup.click(Role::ListBoxOption, "Commit 3", 2, cx);
    assert_eq!(setup.chosen(cx).as_deref(), Some("Commit 3"));
    assert_eq!(setup.opened.borrow().len(), 1);
}

#[gpui_kit::test]
async fn a_search_narrows_the_list(cx: &mut TestAppContext) {
    let setup = Setup::new(repo(BLOCK * 2), cx).await;
    setup.press("end ctrl-f", cx);
    cx.simulate_input(setup.window, "commit 51");
    setup.settle(cx);
    let rows = setup.labels(Role::ListBoxOption, cx);
    assert!(rows[0].starts_with("Commit 512"), "{rows:?}");
    let count = |cx: &TestAppContext| setup.view.read_with(cx, |view, _| view.count());
    // 51, 151, 251, 351, 451, 510 to 512, and a few whose id begins like that.
    assert!((8..30).contains(&count(cx)), "{}", count(cx));
    setup.press("enter home down", cx);
    assert_eq!(setup.chosen(cx).as_deref(), Some("Commit 511"));

    setup.press("ctrl-f end", cx);
    cx.simulate_input(setup.window, "x");
    setup.settle(cx);
    assert_eq!(count(cx), 0);
    assert_eq!(setup.labels(Role::ListBoxOption, cx), [""; 0]);
    setup.press("enter", cx);

    // The commit that was found stays chosen among all others.
    setup.press("ctrl-f escape", cx);
    assert_eq!(count(cx), BLOCK * 2 + 1);
    assert_eq!(setup.chosen(cx).as_deref(), Some("Commit 511"));
    setup.press("down", cx);
    assert_eq!(setup.chosen(cx).as_deref(), Some("Commit 510"));
}

#[gpui_kit::test]
async fn new_commits_do_not_move_what_is_read(cx: &mut TestAppContext) {
    let setup = Setup::new(repo(BLOCK * 2), cx).await;
    setup.press("end up", cx);
    let place = |cx: &mut TestAppContext| {
        let view = setup.view.clone();
        cx.update(|cx| view.read(cx).place(cx))
    };
    let (before, chosen) = (place(cx), setup.chosen(cx));
    assert!(before.is_some());
    setup.repo.commit("New");
    setup.view.update(cx, HistoryView::refresh);
    setup.settle(cx);
    assert_eq!(
        setup.view.read_with(cx, |view, _| view.count()),
        BLOCK * 2 + 2
    );
    assert_eq!((place(cx), setup.chosen(cx)), (before, chosen));

    // At the start, they come into sight.
    setup.press("home", cx);
    setup.repo.commit("Newer");
    setup.view.update(cx, HistoryView::refresh);
    setup.settle(cx);
    let rows = setup.labels(Role::ListBoxOption, cx);
    assert!(
        rows[0].starts_with("Newer, Ada, 2 Jan 2026, current branch main"),
        "{rows:?}"
    );
}

#[gpui_kit::test]
async fn the_current_branch_can_be_shown_alone(cx: &mut TestAppContext) {
    let setup = Setup::new(repo(3), cx).await;
    assert_eq!(setup.labels(Role::ListBoxOption, cx).len(), 4);
    setup.click(Role::RadioButton, "Current", 1, cx);
    let rows = setup.labels(Role::ListBoxOption, cx);
    assert_eq!(rows.len(), 3);
    assert!(rows[0].starts_with("Commit 3"));

    // Nobody could tell which branches the history of a file is about.
    let file = HistoryOf::File(RepoPath::parse("none.txt").unwrap());
    setup.view.update(cx, |view, cx| view.set_of(file, cx));
    setup.settle(cx);
    assert_eq!(setup.labels(Role::ListBoxOption, cx), [""; 0]);
    assert_eq!(setup.labels(Role::RadioButton, cx), [""; 0]);
}

#[gpui_kit::test]
async fn a_failure_is_told_and_keeps_what_was_read(cx: &mut TestAppContext) {
    let setup = Setup::new(repo(3), cx).await;
    setup.repo.rename(".git", "gone");
    setup.view.update(cx, HistoryView::refresh);
    setup.settle(cx);
    let failed = |cx: &TestAppContext| {
        setup
            .view
            .read_with(cx, |view, _| matches!(view.progress, Progress::Failed(_)))
    };
    assert!(failed(cx));
    assert_eq!(setup.labels(Role::ListBoxOption, cx).len(), 4);
    // Those are not an answer to another question.
    setup
        .view
        .update(cx, |view, cx| view.set_of(HistoryOf::CurrentBranch, cx));
    setup.settle(cx);
    assert!(failed(cx));
    assert_eq!(setup.labels(Role::ListBoxOption, cx), [""; 0]);
    setup.repo.rename("gone", ".git");
    setup.view.update(cx, HistoryView::refresh);
    setup.settle(cx);
    assert!(!failed(cx));
    assert_eq!(setup.labels(Role::ListBoxOption, cx).len(), 3);
}
