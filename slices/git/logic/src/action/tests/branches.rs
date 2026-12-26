//! Tests of switching, making, renaming and deleting branches.

use super::servers::with_server;
use super::*;
use crate::{RemoteBranch, SwitchTo};

fn name(text: &str) -> BranchName {
    BranchName::parse(text).unwrap()
}

fn switch(repo: &Repo, to: SwitchTo) -> Result<(), ActionError> {
    act(repo, &Action::Switch(to))
}

fn current(repo: &Repo) -> String {
    git(repo, &["branch", "--show-current"])
}

fn delete(repo: &Repo, branch: &str) -> BranchDeletion {
    let tip = git(repo, &["rev-parse", &format!("refs/heads/{branch}")]);
    BranchDeletion::new(name(branch), CommitId::parse(tip).unwrap())
}

/// On `main`, with the branch `side` that has another `a` and a new file `new`.
fn with_side() -> Repo {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.write("b", "one\n");
    repo.commit("First");
    repo.git(&["switch", "--quiet", "--create", "side"]);
    repo.write("a", "side\n");
    repo.write("new", "side\n");
    repo.commit("Aside");
    repo.git(&["switch", "--quiet", "main"]);
    repo
}

#[test]
fn changes_that_are_not_in_the_way_come_along() {
    let repo = with_side();
    repo.write("b", "mine\n");
    switch(&repo, SwitchTo::Branch(name("side"))).unwrap();
    assert_eq!(current(&repo), "side");
    assert_eq!(git(&repo, &["status", "--porcelain"]), " M b");
    switch(&repo, SwitchTo::New(name("feat/x"))).unwrap();
    assert_eq!(current(&repo), "feat/x");
    assert_eq!(git(&repo, &["status", "--porcelain"]), " M b");
    switch(&repo, SwitchTo::Branch(name("main"))).unwrap();
    assert_eq!(std::fs::read(repo.at("b")).unwrap(), b"mine\n");
}

#[test]
fn what_is_in_the_way_is_named_and_stays() {
    let repo = with_side();
    let to_side = || switch(&repo, SwitchTo::Branch(name("side")));
    repo.write("a", "mine\n");
    assert_fails(to_side(), "\ta\n");
    // Also if it is staged.
    repo.git(&["add", "a"]);
    assert_fails(to_side(), "\ta\n");
    assert_eq!(std::fs::read(repo.at("a")).unwrap(), b"mine\n");
    repo.git(&["checkout", "--quiet", "HEAD", "a"]);
    // A file that git does not know.
    repo.write("new", "mine\n");
    assert_fails(to_side(), "\tnew\n");
    assert_eq!(std::fs::read(repo.at("new")).unwrap(), b"mine\n");
    assert_eq!(current(&repo), "main");
}

#[test]
fn an_ignored_file_is_not_replaced() {
    let repo = with_side();
    repo.write(".git/info/exclude", "new\n");
    repo.write("new", "secret\n");
    let to_side = || switch(&repo, SwitchTo::Branch(name("side")));
    assert_fails(to_side(), "\tnew\n");
    assert_eq!(std::fs::read(repo.at("new")).unwrap(), b"secret\n");
    // Nor if it is in a folder that would become a file.
    repo.remove("new");
    repo.write(".git/info/exclude", "in\n");
    repo.write("new/in", "secret\n");
    assert_fails(to_side(), "\tnew\n");
    assert_eq!(std::fs::read(repo.at("new/in")).unwrap(), b"secret\n");
}

#[test]
fn a_branch_of_a_server_gets_one_here_that_follows_it() {
    let (repo, _server) = with_server();
    repo.git(&["push", "--quiet", "origin", "main:feat/x"]);
    let remote = found(&repo).branches(&Control::default()).unwrap().remote;
    let [feat] = <[RemoteBranch; 1]>::try_from(remote).unwrap();
    switch(&repo, SwitchTo::Remote(feat)).unwrap();
    assert_eq!(current(&repo), "feat/x");
    let upstream = git(&repo, &["rev-parse", "--abbrev-ref", "@{upstream}"]);
    assert_eq!(upstream, "origin/feat/x");
    // A new branch follows nothing until it is pushed.
    switch(&repo, SwitchTo::New(name("own"))).unwrap();
    let upstream = repo.try_git(&["rev-parse", "--abbrev-ref", "@{upstream}"]);
    assert!(!upstream.status.success());
}

#[test]
fn commits_without_a_branch_are_not_left() {
    let repo = with_side();
    // A branch of the same name is something else.
    repo.git(&["tag", "side", "main"]);
    switch(&repo, SwitchTo::Tag(name("side"))).unwrap();
    assert_eq!(current(&repo), "");
    let first = git(&repo, &["rev-parse", "main"]);
    assert_eq!(git(&repo, &["rev-parse", "HEAD"]), first);
    repo.commit("Adrift");
    let result = switch(&repo, SwitchTo::Branch(name("main")));
    assert!(matches!(result, Err(ActionError::Adrift(1))), "{result:?}");
    switch(&repo, SwitchTo::New(name("found"))).unwrap();
    switch(&repo, SwitchTo::Branch(name("main"))).unwrap();
    assert_eq!(git(&repo, &["log", "-1", "--format=%s", "found"]), "Adrift");
}

#[test]
fn renaming_never_takes_the_name_of_another_branch() {
    let repo = with_side();
    let rename = |from, to| {
        let (from, to) = (name(from), name(to));
        act(&repo, &Action::RenameBranch { from, to })
    };
    assert_fails(rename("main", "side"), "side");
    rename("main", "trunk").unwrap();
    assert_eq!(current(&repo), "trunk");
    rename("side", "feat/side").unwrap();
    let names = git(&repo, &["branch", "--format=%(refname:short)"]);
    assert_eq!(names, "feat/side\ntrunk");
}

#[test]
fn the_only_name_of_commits_goes_after_a_yes() {
    let repo = with_side();
    repo.git(&["branch", "same"]);
    act(&repo, &Action::DeleteBranch(delete(&repo, "same"))).unwrap();

    let side = delete(&repo, "side");
    let result = act(&repo, &Action::DeleteBranch(side.clone()));
    let Err(ActionError::OnlyThere(lost)) = result else {
        panic!("{result:?}");
    };
    let subjects: Vec<_> = lost.iter().map(|commit| &*commit.subject).collect();
    assert_eq!(subjects, ["Aside"]);
    // The answer was about these commits, and not about one that came later.
    repo.git(&["switch", "--quiet", "side"]);
    repo.commit("Later");
    repo.git(&["switch", "--quiet", "main"]);
    let result = act(&repo, &Action::DeleteBranch(side.with_its_commits()));
    assert!(
        matches!(result, Err(ActionError::BranchMoved)),
        "{result:?}"
    );
    let side = delete(&repo, "side").with_its_commits();
    act(&repo, &Action::DeleteBranch(side)).unwrap();
    assert_eq!(
        git(&repo, &["branch", "--format=%(refname)"]),
        "refs/heads/main"
    );
}

#[test]
fn a_branch_whose_commits_are_elsewhere_needs_no_question() {
    let repo = with_side();
    // Merged into another branch than the current one, or only known on a server.
    repo.git(&["update-ref", "refs/remotes/origin/side", "side"]);
    act(&repo, &Action::DeleteBranch(delete(&repo, "side"))).unwrap();
    // The one that is checked out stays.
    let main = delete(&repo, "main").with_its_commits();
    assert!(act(&repo, &Action::DeleteBranch(main)).is_err());
    assert_eq!(current(&repo), "main");
}
