//! Tests of the view with real repositories.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::TestAppContext;
use gpui_kit::test::TestQueryExt as _;
use onyx_git::{Action, Message, Programs};
use onyx_testkit::Repo;

use super::*;

mod amending;
mod branches;
mod discarding;
mod stashes;

use crate::testing::Shown;
use crate::{RepositoriesEvent, Wanted};

async fn open(repo: Repo, part: Part, cx: &mut TestAppContext) -> Shown<RepositoryView> {
    let folder = repo.path();
    let shown = Shown::new(repo, cx, move |repositories, window, cx| {
        let all = repositories.clone();
        let mut view = RepositoryView::new(folder, all, Ground::Base, window, cx);
        view.show(part, cx);
        view
    })
    .await;
    let view = shown.view.clone();
    shown.wait("the repository", cx, |_, cx| view.read(cx).is_settled(cx));
    shown
}

fn repo() -> Repo {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    repo
}

/// Waits until so many commits are in the list.
#[track_caller]
fn wait_for_commits(shown: &Shown<RepositoryView>, count: usize, cx: &mut TestAppContext) {
    let view = shown.view.clone();
    shown.wait(&format!("{count} commits"), cx, |_, cx| {
        view.read(cx).history.read(cx).count() == count
    });
}

fn staged(shown: &Shown<RepositoryView>) -> String {
    let names = shown.repo.git(&["diff", "--cached", "--name-only"]);
    String::from_utf8(names).unwrap()
}

/// Everything that the view tells, or all views do.
fn note<E: Clone + 'static, V: EventEmitter<E>>(
    from: &Entity<V>,
    cx: &mut TestAppContext,
) -> Rc<RefCell<Vec<E>>> {
    let told = Rc::new(RefCell::new(Vec::new()));
    let notes = Rc::clone(&told);
    cx.update(|cx| {
        let note = move |_, event: &E, _: &mut App| notes.borrow_mut().push(event.clone());
        cx.subscribe(from, note).detach();
    });
    told
}

#[gpui_kit::test]
async fn it_follows_what_is_done_in_a_terminal(cx: &mut TestAppContext) {
    let shown = open(repo(), Part::Changes, cx).await;
    shown.wait_for("Nothing has changed.", cx);
    shown.repo.write("a", "two\n");
    shown.wait_for("a, changed", cx);
    shown.repo.commit("Second");
    shown.wait_for("Nothing has changed.", cx);
    shown
        .view
        .update(cx, |view, cx| view.show(Part::History, cx));
    wait_for_commits(&shown, 2, cx);
    shown.wait_for("2 commits", cx);
    // A branch elsewhere, which says nothing about the files.
    let tree = "HEAD^{tree}";
    let id = shown
        .repo
        .git(&["commit-tree", "-m", "Aside", "-p", "HEAD", tree]);
    let id = String::from_utf8(id).unwrap();
    shown
        .repo
        .git(&["update-ref", "refs/heads/side", id.trim()]);
    wait_for_commits(&shown, 3, cx);
}

#[gpui_kit::test]
async fn what_is_chosen_is_told(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("a", "two\n");
    let shown = open(repo, Part::Changes, cx).await;
    let told = note::<RepositoryEvent, _>(&shown.view, cx);
    shown.click("a, changed", 2, cx);
    shown
        .view
        .update(cx, |view, cx| view.show(Part::History, cx));
    wait_for_commits(&shown, 1, cx);
    cx.update_window(shown.window, |_, window, cx| {
        window.focus(&shown.view.focus_handle(cx), cx);
    })
    .unwrap();
    shown.press("down enter", cx);
    let id = shown.repo.git(&["rev-parse", "HEAD"]);
    let id = CommitId::parse(id.trim_ascii()).unwrap();
    let path = RepoPath::parse("a").unwrap();
    let change = |choice| RepositoryEvent::Change(Area::Files, path.clone(), choice);
    assert_eq!(
        *told.borrow(),
        [
            change(Choice::Pressed),
            change(Choice::Opened),
            RepositoryEvent::Commit(id.clone(), Choice::Moved),
            RepositoryEvent::Commit(id, Choice::Opened),
        ]
    );
}

#[gpui_kit::test]
async fn files_are_staged_and_committed(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("a", "two\n");
    repo.write("b", "one\n");
    let shown = open(repo, Part::Changes, cx).await;
    shown.wait_for("Nothing is staged", cx);
    shown.click("Stage all", 1, cx);
    shown.wait_for("b, added, staged", cx);
    assert_eq!(staged(&shown), "a\nb\n");
    // With the keys, and only one of them.
    shown.click("b, added, staged", 1, cx);
    shown.press("space", cx);
    shown.wait_for("b, not under version control", cx);
    assert_eq!(staged(&shown), "a\n");

    let message = shown
        .view
        .read_with(cx, |view, cx| view.commit.read(cx).message.clone());
    cx.update_window(shown.window, |_, window, cx| {
        message.update(cx, |message, cx| message.focus(window, cx));
    })
    .unwrap();
    cx.simulate_input(shown.window, "Why");
    shown.wait_for("Commit 1 file to main", cx);
    shown.press("ctrl-enter", cx);
    shown.wait_for("Nothing is staged", cx);
    let last = shown.repo.git(&["log", "-1", "--format=%s", "--name-only"]);
    assert_eq!(String::from_utf8(last).unwrap(), "Why\n\na\n");
    assert_eq!(message.read_with(cx, |message, _| message.value()), "");
}

#[gpui_kit::test]
async fn hooks_wait_for_an_answer_and_can_refuse(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("a", "two\n");
    repo.git(&["add", "a"]);
    repo.script(".git/hooks/pre-commit", "echo 'too long'; exit 1");
    let shown = open(repo, Part::Changes, cx).await;
    let told = note::<RepositoriesEvent, _>(&shown.repositories, cx);
    let root = shown.repo.path();
    let wanted = cx
        .update(|cx| shown.view.read(cx).root(cx).cloned())
        .unwrap();
    assert_eq!(wanted, root);
    shown.repositories.update(cx, |repositories, cx| {
        repositories.write(&root, "Why", cx);
    });
    shown.click("Commit 1 file to main", 1, cx);
    let question = |event: &RepositoriesEvent| match event {
        RepositoriesEvent::TrustWanted {
            programs, wanted, ..
        } => Some((programs.clone(), wanted.clone())),
        RepositoriesEvent::AmendingDoubted { .. }
        | RepositoriesEvent::DiscardWanted { .. }
        | RepositoriesEvent::DeletingDoubted { .. }
        | RepositoriesEvent::DroppingDoubted { .. }
        | RepositoriesEvent::FilesWillChange { .. }
        | RepositoriesEvent::Asked { .. }
        | RepositoriesEvent::Failed { .. }
        | RepositoriesEvent::KnownChanged => None,
    };
    shown.wait("a question", cx, |_, _| {
        told.borrow().iter().any(|event| question(event).is_some())
    });
    let asked = told.borrow().iter().find_map(question);
    let (programs, wanted) = asked.unwrap();
    assert_eq!(programs.words().collect::<Vec<_>>(), ["hook pre-commit"]);
    shown.repositories.update(cx, |repositories, cx| {
        repositories.trust(&root, programs, wanted, cx);
    });
    shown.wait_for("Could not commit: too long", cx);
    // The message is not lost, and the answer is known.
    shown.repositories.read_with(cx, |repositories, _| {
        assert_eq!(repositories.known().message(&root), "Why");
        assert!(!repositories.known().accepted(&root).is_empty());
    });
}

#[gpui_kit::test]
async fn a_hook_can_let_a_commit_pass_with_a_warning(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("a", "two\n");
    repo.git(&["add", "a"]);
    repo.script(".git/hooks/post-commit", "echo 'a bit long'");
    let shown = open(repo, Part::Changes, cx).await;
    let root = shown.repo.path();
    let programs = Programs::from_words(["hook post-commit".into()]);
    let commit = Wanted::Act(Action::Commit(Message::parse("Why").unwrap()));
    shown.repositories.update(cx, |repositories, cx| {
        repositories.trust(&root, programs, commit, cx);
    });
    shown.wait_for("The commit was made: a bit long", cx);
    shown.click("Hide what was said", 1, cx);
    shown.wait("silence", cx, |window, _| {
        window.try_find_by_label("Hide what was said").is_none()
    });
}

#[gpui_kit::test]
async fn a_folder_without_a_repository_says_so(cx: &mut TestAppContext) {
    let repo = repo();
    repo.rename(".git", "elsewhere");
    let shown = open(repo, Part::History, cx).await;
    shown.wait_for("This folder is in no git repository.", cx);
}

#[gpui_kit::test]
async fn a_conflict_and_another_repository_are_not_staged_with_everything(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["switch", "--quiet", "--create", "side"]);
    repo.write("a", "side\n");
    repo.commit("Side");
    repo.git(&["switch", "--quiet", "main"]);
    repo.write("a", "main\n");
    repo.commit("Main");
    assert!(!repo.try_git(&["merge", "side"]).status.success());
    repo.git(&["init", "--quiet", "inner"]);
    let shown = open(repo, Part::Changes, cx).await;
    shown.wait_for("inner, another repository", cx);
    let all = |cx: &App| {
        let files = shown.view.read(cx).files.read(cx);
        files.acts_on_all(Area::Files)
    };
    assert!(!cx.read(all));
    shown.repo.write("new", "one\n");
    shown.wait_for("new, not under version control", cx);
    assert!(cx.read(all));
}

#[gpui_kit::test]
async fn a_repository_that_is_broken_says_so(cx: &mut TestAppContext) {
    let shown = open(repo(), Part::Changes, cx).await;
    shown.wait_for("Nothing has changed.", cx);
    shown.repo.write(".git/index", "no index");
    let said = shown.repo.try_git(&["status"]).stderr;
    let said = String::from_utf8(said).unwrap();
    let words = format!("The changes could not be read. Git says: {}", said.trim());
    shown.wait_for(&words, cx);
    shown
        .view
        .update(cx, |view, cx| view.show(Part::History, cx));
    shown.wait_for(&words, cx);
}
