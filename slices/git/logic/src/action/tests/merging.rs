//! Tests of merging what a server has, and of the way back.

use super::servers::{publish, with_server};
use super::*;
use crate::{ConfirmedAbort, Distance, Unfinished};

/// Both sides have a commit of their own. Ours changes `a` and `ours`, theirs this file
/// and `theirs`.
fn apart(theirs: &str) -> (Repo, Repo) {
    let (repo, server) = with_server();
    for name in ["ours", "theirs", "aside", "staged"] {
        repo.write(name, "one\n");
    }
    repo.commit("More");
    publish(&repo);
    let other = Repo::new();
    let place = server.at("bare");
    let place = place.to_str().unwrap();
    other.git(&["pull", "--quiet", place, "main"]);
    other.write(theirs, "server\n");
    other.write("theirs", "server\n");
    other.write("brought", "server\n");
    other.commit("Theirs");
    other.git(&["push", "--quiet", place, "main"]);
    repo.write("a", "mine\n");
    repo.write("ours", "mine\n");
    repo.commit("Ours");
    (repo, server)
}

fn read(repo: &Repo, name: &str) -> String {
    std::fs::read_to_string(repo.at(name)).unwrap()
}

fn unfinished(repo: &Repo) -> Option<Unfinished> {
    found(repo).unfinished(&Control::default()).unwrap()
}

fn status(repo: &Repo) -> String {
    git(repo, &["status", "--porcelain"])
}

#[test]
fn both_sides_come_together_only_if_the_user_wants_it() {
    let (repo, _server) = apart("theirs");
    // The user may like other ways, but not from here.
    repo.git(&["config", "merge.ff", "only"]);
    repo.git(&["config", "branch.main.mergeOptions", "--squash --no-commit"]);
    let ours = git(&repo, &["rev-parse", "HEAD"]);
    let result = act(&repo, &Action::Pull);
    let Err(ActionError::Diverged { theirs, distance }) = result else {
        panic!("{result:?}");
    };
    assert_eq!(theirs.to_string(), "origin/main");
    let one = Distance {
        ahead: 1,
        behind: 1,
    };
    assert_eq!(distance, one);
    assert_eq!(git(&repo, &["rev-parse", "HEAD"]), ours);

    // Something that is not committed, and not in the way.
    repo.write("aside", "mine\n");
    act(&repo, &Action::Merge).unwrap();
    assert_eq!(
        git(&repo, &["log", "-1", "--format=%s"]),
        "Merge remote-tracking branch 'origin/main'"
    );
    assert_eq!(git(&repo, &["rev-parse", "HEAD^1"]), ours);
    assert_eq!(read(&repo, "theirs"), "server\n");
    assert_eq!(read(&repo, "a"), "mine\n");
    assert_eq!(status(&repo), " M aside");
    assert_eq!(unfinished(&repo), None);
    act(&repo, &Action::Push).unwrap();
    // Nothing is new now.
    act(&repo, &Action::Pull).unwrap();
}

#[test]
fn a_changed_file_in_the_way_stops_a_merge_before_it_begins() {
    let (repo, _server) = apart("theirs");
    act(&repo, &Action::Fetch).unwrap();
    repo.write("theirs", "mine\n");
    assert_fails(act(&repo, &Action::Merge), "\ttheirs\n");
    assert_eq!(read(&repo, "theirs"), "mine\n");
    assert_eq!(unfinished(&repo), None);
}

#[test]
fn what_git_does_not_know_is_never_replaced() {
    let (repo, _server) = apart("a");
    repo.write(".git/info/exclude", "brought\n");
    act(&repo, &Action::Fetch).unwrap();
    repo.write("brought", "secret\n");
    assert_in_the_way(act(&repo, &Action::Merge), "brought");
    // The same if git only has to move forward.
    let ours = git(&repo, &["rev-parse", "HEAD"]);
    repo.git(&["reset", "--quiet", "--hard", "HEAD~"]);
    assert_in_the_way(act(&repo, &Action::Pull), "brought");
    assert_eq!(read(&repo, "brought"), "secret\n");
    assert_eq!(unfinished(&repo), None);

    repo.git(&["reset", "--quiet", "--hard", &ours]);
    repo.remove("brought");
    let result = act(&repo, &Action::Merge);
    assert!(
        matches!(result, Err(ActionError::Conflicts(_))),
        "{result:?}"
    );
    // Nor on the way back, where a file of ours returns.
    repo.git(&["rm", "--quiet", "--force", "a"]);
    repo.write("a/brought", "secret\n");
    let abort = Action::AbortMerge(ConfirmedAbort::by_the_user());
    assert_in_the_way(act(&repo, &abort), "a/brought");
    assert_eq!(read(&repo, "a/brought"), "secret\n");
    repo.rename("a/brought", "kept");
    act(&repo, &abort).unwrap();
    assert_eq!(read(&repo, "a"), "mine\n");
}

/// A merge that has stopped at `a`.
fn stopped() -> (Repo, Repo) {
    let (repo, server) = apart("a");
    act(&repo, &Action::Fetch).unwrap();
    repo.write("aside", "mine\n");
    let result = act(&repo, &Action::Merge);
    let Err(ActionError::Conflicts(files)) = result else {
        panic!("{result:?}");
    };
    assert_eq!(files, [RepoPath::parse("a").unwrap()]);
    assert_eq!(unfinished(&repo), Some(Unfinished::Merge));
    (repo, server)
}

#[test]
fn a_merge_is_finished_once_its_conflicts_are_solved() {
    let (repo, _server) = stopped();
    assert_fails(act(&repo, &Action::ConcludeMerge), "a");
    assert_eq!(unfinished(&repo), Some(Unfinished::Merge));
    // Solved in favour of ours, so that the file itself has nothing to commit.
    repo.write("a", "mine\n");
    repo.git(&["add", "a"]);
    act(&repo, &Action::ConcludeMerge).unwrap();
    assert_eq!(
        git(&repo, &["log", "-1", "--format=%B"]).trim_end(),
        "Merge remote-tracking branch 'origin/main'"
    );
    assert_eq!(status(&repo), " M aside");
    for action in [
        Action::ConcludeMerge,
        Action::AbortMerge(ConfirmedAbort::by_the_user()),
    ] {
        let result = act(&repo, &action);
        assert!(matches!(result, Err(ActionError::NoMerge)), "{result:?}");
    }
}

#[test]
fn aborting_leaves_alone_what_is_not_of_the_merge() {
    let (repo, _server) = stopped();
    let abort = Action::AbortMerge(ConfirmedAbort::by_the_user());
    repo.write("a", "half solved\n");
    // All of this was staged meanwhile, and git alone would throw it away.
    repo.write("staged", "mine\n");
    repo.write("new", "mine\n");
    repo.git(&["add", "staged", "new"]);
    repo.write("new", "mine, more\n");
    repo.git(&["mv", "ours", "renamed"]);
    // Changed after the merge, in a file of it: git refuses, and nothing is lost.
    repo.write("theirs", "mine\n");
    assert_fails(act(&repo, &abort), "theirs");
    assert_eq!(read(&repo, "theirs"), "mine\n");
    assert_eq!(unfinished(&repo), Some(Unfinished::Merge));

    repo.write("theirs", "server\n");
    act(&repo, &abort).unwrap();
    assert_eq!(unfinished(&repo), None);
    assert_eq!(read(&repo, "a"), "mine\n");
    assert_eq!(read(&repo, "theirs"), "one\n");
    assert!(!repo.at("brought").exists());
    assert_eq!(read(&repo, "aside"), "mine\n");
    assert_eq!(read(&repo, "staged"), "mine\n");
    assert_eq!(read(&repo, "new"), "mine, more\n");
    assert_eq!(read(&repo, "renamed"), "mine\n");
}

/// Both sides have changed `c`. We have also moved `old` and `moved`, and changed `both`.
/// They have added to `old`, changed `moved`, and made a folder of `both`.
fn moved() -> (Repo, Repo) {
    let (repo, server) = with_server();
    let long = "a line that is long enough\n".repeat(20);
    for name in ["old/one", "old/two", "old/three", "moved"] {
        repo.write(name, &format!("{name}\n{long}"));
    }
    repo.write("both", "one\n");
    repo.write("c", "one\n");
    repo.commit("More");
    publish(&repo);
    let other = Repo::new();
    let place = server.at("bare");
    let place = place.to_str().unwrap();
    other.git(&["pull", "--quiet", place, "main"]);
    other.write("old/x.ig", "server\n");
    other.write("moved", &format!("moved\n{long}server\n"));
    other.write("c", "server\n");
    other.remove("both");
    other.write("both/in", "server\n");
    other.commit("Theirs");
    other.git(&["push", "--quiet", place, "main"]);
    repo.git(&["mv", "old", "new"]);
    repo.git(&["mv", "moved", "elsewhere"]);
    repo.write("both", "mine\n");
    repo.write("c", "mine\n");
    repo.commit("Ours");
    repo.write(".git/info/exclude", "*.ig\n*~*\n");
    act(&repo, &Action::Fetch).unwrap();
    (repo, server)
}

#[test]
fn nothing_is_replaced_where_git_puts_a_file_elsewhere() {
    let (repo, _server) = moved();
    for path in ["new/x.ig", "both~HEAD"] {
        repo.write(path, "secret\n");
        assert_in_the_way(act(&repo, &Action::Merge), path);
        assert_eq!(read(&repo, path), "secret\n");
        repo.remove(path);
    }
    // Nothing is written here, so nothing is in the way.
    repo.write("old/x.ig", "secret\n");
    let result = act(&repo, &Action::Merge);
    assert!(
        matches!(result, Err(ActionError::Conflicts(_))),
        "{result:?}"
    );
    assert_eq!(read(&repo, "new/x.ig"), "server\n");
    assert_eq!(read(&repo, "old/x.ig"), "secret\n");
}

#[test]
fn aborting_takes_back_what_was_merged_into_a_moved_file() {
    let (repo, _server) = moved();
    let before = read(&repo, "elsewhere");
    act(&repo, &Action::Merge).unwrap_err();
    assert_ne!(read(&repo, "elsewhere"), before);
    let abort = Action::AbortMerge(ConfirmedAbort::by_the_user());
    act(&repo, &abort).unwrap();
    assert_eq!(read(&repo, "elsewhere"), before);
    assert_eq!(read(&repo, "both"), "mine\n");
    assert!(!repo.at("new/x.ig").exists());
    assert_eq!(status(&repo), "");
}
