//! Tests of throwing changes away, as far as this slice goes.

use onyx_git::Discarded;

use super::*;
use crate::Restorer;

/// The files and what restores them, once the view has asked for it.
fn wanted(
    shown: &Shown<RepositoryView>,
    told: &Rc<RefCell<Vec<RepositoriesEvent>>>,
    cx: &mut TestAppContext,
) -> (Vec<Discarded>, Restorer) {
    let found = || {
        told.borrow().iter().rev().find_map(|event| match event {
            RepositoriesEvent::DiscardWanted {
                files, restorer, ..
            } => Some((files.files().iter().cloned().collect(), restorer.clone())),
            RepositoriesEvent::AmendingDoubted { .. }
            | RepositoriesEvent::TrustWanted { .. }
            | RepositoriesEvent::DeletingDoubted { .. }
            | RepositoriesEvent::DroppingDoubted { .. }
            | RepositoriesEvent::FilesWillChange { .. }
            | RepositoriesEvent::Asked { .. }
            | RepositoriesEvent::Failed { .. }
            | RepositoriesEvent::KnownChanged => None,
        })
    };
    shown.wait("the wish", cx, |_, _| found().is_some());
    let found = found().unwrap();
    told.borrow_mut().clear();
    found
}

#[gpui_kit::test]
async fn the_mouse_and_the_keys_throw_changes_away(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("b", "one\n");
    repo.commit("Second");
    repo.write("a", "two\n");
    repo.remove("b");
    repo.write("c", "one\n");
    let shown = open(repo, Part::Changes, cx).await;
    let told = note::<RepositoriesEvent, _>(&shown.repositories, cx);
    let path = |name: &str| RepoPath::parse(name).unwrap();

    shown.click("Discard the changes of c", 1, cx);
    assert_eq!(wanted(&shown, &told, cx).0, [Discarded::New(path("c"))]);
    shown.click("b, deleted", 1, cx);
    shown.press("delete", cx);
    let (files, restorer) = wanted(&shown, &told, cx);
    assert_eq!(files, [Discarded::Missing(path("b"))]);
    shown.click("Discard all changes", 1, cx);
    let (all, _) = wanted(&shown, &told, cx);
    assert_eq!(all.len(), 3);

    // It never writes over a file.
    let place = |name: &str| AbsPath::parse(shown.repo.at(name)).unwrap();
    restorer.restore(&[place("b")]).unwrap();
    shown.wait_for("a, changed", cx);
    let refused = restorer.restore(&[place("a")]).unwrap_err();
    assert!(refused.contains("already something"), "{refused}");
    assert_eq!(std::fs::read(shown.repo.at("a")).unwrap(), b"two\n");

    // What is staged has to be taken back first.
    shown.click("Stage a", 1, cx);
    shown.wait_for("a, changed, staged", cx);
    shown.click("a, changed, staged", 1, cx);
    told.borrow_mut().clear();
    shown.press("delete", cx);
    assert!(told.borrow().is_empty());
}

#[gpui_kit::test]
async fn unknown_programs_are_asked_about_before_anything_moves(cx: &mut TestAppContext) {
    let repo = repo();
    repo.write("a", "two\n");
    repo.git(&["config", "filter.x.smudge", "cat"]);
    let shown = open(repo, Part::Changes, cx).await;
    let told = note::<RepositoriesEvent, _>(&shown.repositories, cx);
    shown.click("Discard the changes of a", 1, cx);
    let question = || {
        told.borrow().iter().find_map(|event| match event {
            RepositoriesEvent::TrustWanted {
                programs, wanted, ..
            } => Some((programs.clone(), wanted.clone())),
            RepositoriesEvent::DiscardWanted { .. } => panic!("nobody was asked"),
            RepositoriesEvent::AmendingDoubted { .. }
            | RepositoriesEvent::DeletingDoubted { .. }
            | RepositoriesEvent::DroppingDoubted { .. }
            | RepositoriesEvent::FilesWillChange { .. }
            | RepositoriesEvent::Asked { .. }
            | RepositoriesEvent::Failed { .. }
            | RepositoriesEvent::KnownChanged => None,
        })
    };
    shown.wait("a question", cx, |_, _| question().is_some());
    let (programs, wish) = question().unwrap();
    let root = shown.repo.path();
    shown.repositories.update(cx, |repositories, cx| {
        repositories.trust(&root, programs, wish, cx);
    });
    let (files, _) = wanted(&shown, &told, cx);
    assert_eq!(files, [Discarded::Changed(RepoPath::parse("a").unwrap())]);
}
