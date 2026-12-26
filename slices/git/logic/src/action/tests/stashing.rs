//! Tests of putting changes aside and getting them back.

use super::*;
use crate::{ConfirmedDrop, DiffOf, Stash};

fn stash(repo: &Repo, message: &str) -> Result<(), ActionError> {
    act(repo, &Action::Stash(Message::parse(message)))
}

fn stashes(repo: &Repo) -> Vec<Stash> {
    found(repo).stashes(&Control::default()).unwrap()
}

fn apply(repo: &Repo, stash: &Stash) -> Result<(), ActionError> {
    act(repo, &Action::ApplyStash(stash.id.clone()))
}

fn status(repo: &Repo) -> String {
    String::from_utf8(repo.git(&["status", "--porcelain"])).unwrap()
}

fn read(repo: &Repo, name: &str) -> String {
    std::fs::read_to_string(repo.at(name)).unwrap()
}

/// A file with something staged and something more, and one that git does not know.
fn changed() -> Repo {
    let repo = Repo::new();
    repo.write(".gitignore", "*.log\n");
    repo.write("a", "one\n");
    repo.commit("First");
    repo.write("a", "two\n");
    repo.git(&["add", "a"]);
    repo.write("a", "three\n");
    repo.write("in/new", "new\n");
    repo.write("in/x.log", "ignored\n");
    repo
}

#[test]
fn everything_comes_back_as_it_was() {
    let repo = changed();
    assert_eq!(stashes(&repo), []);
    stash(&repo, "Try it").unwrap();
    assert_eq!(status(&repo), "");
    assert_eq!(read(&repo, "in/x.log"), "ignored\n");
    let [one] = <[Stash; 1]>::try_from(stashes(&repo)).unwrap();
    assert_eq!(one.message.as_deref(), Some("Try it"));
    assert_eq!(one.branch.as_deref(), Some("main"));
    apply(&repo, &one).unwrap();
    assert_eq!(status(&repo), "MM a\n?? in/\n");
    assert_eq!(read(&repo, "a"), "three\n");
    // It is still there, in case that was a mistake.
    assert_eq!(stashes(&repo), [one]);
}

#[test]
fn new_files_are_part_of_what_is_shown() {
    let repo = changed();
    stash(&repo, "").unwrap();
    let [one] = <[Stash; 1]>::try_from(stashes(&repo)).unwrap();
    assert_eq!(one.message, None);
    let diff = found(&repo).diff(&DiffOf::Commit(one.id), &Control::default());
    let files = diff.unwrap().files;
    let names: Vec<_> = files.iter().map(|file| file.path.as_path()).collect();
    assert_eq!(names, [std::path::Path::new("a"), "in/new".as_ref()]);
}

#[test]
fn nothing_that_is_there_is_replaced() {
    let repo = changed();
    stash(&repo, "").unwrap();
    let one = stashes(&repo).remove(0);
    repo.write("a", "mine\n");
    assert_fails(apply(&repo, &one), "\ta\n");
    assert_eq!(read(&repo, "a"), "mine\n");
    repo.git(&["checkout", "--quiet", "a"]);
    repo.write("in/new", "mine\n");
    let result = apply(&repo, &one);
    let Err(ActionError::AlreadyThere { files, conflicts }) = result else {
        panic!("{result:?}");
    };
    assert_eq!(files, [RepoPath::parse("in/new").unwrap()]);
    assert_eq!(conflicts, []);
    assert_eq!(read(&repo, "in/new"), "mine\n");
}

#[test]
fn everything_else_comes_back_beside_new_files_that_are_there() {
    let repo = changed();
    // More than what is kept of the words of git.
    let name = |number| format!("many/{number}-{}", "x".repeat(100));
    for number in 0..200 {
        repo.write(&name(number), "aside\n");
    }
    stash(&repo, "").unwrap();
    let one = stashes(&repo).remove(0);
    for number in 0..200 {
        repo.write(&name(number), "mine\n");
    }
    repo.write("a", "other\n");
    repo.git(&["commit", "--quiet", "--message", "Second", "a"]);
    let result = apply(&repo, &one);
    let Err(ActionError::AlreadyThere { files, conflicts }) = result else {
        panic!("{result:?}");
    };
    assert_eq!(files.len(), 200);
    assert_eq!(conflicts, [RepoPath::parse("a").unwrap()]);
    assert_eq!(read(&repo, &name(7)), "mine\n");
    // This one was not in the way.
    assert_eq!(read(&repo, "in/new"), "new\n");
    assert_eq!(stashes(&repo), [one]);
}

#[test]
fn it_comes_back_on_top_of_other_commits() {
    let repo = changed();
    stash(&repo, "").unwrap();
    let one = stashes(&repo).remove(0);
    // Something else is staged by now, which has nothing to do with it.
    repo.write("b", "one\n");
    repo.commit("Second");
    repo.write("b", "two\n");
    repo.git(&["add", "b"]);
    apply(&repo, &one).unwrap();
    assert_eq!(read(&repo, "a"), "three\n");
    assert_eq!(read(&repo, "b"), "two\n");
    // Both sides changed the same line: git writes both into the file, and says so.
    repo.git(&["reset", "--quiet", "--hard"]);
    repo.remove("in/new");
    repo.write("a", "other\n");
    repo.commit("Third");
    let result = apply(&repo, &one);
    let Err(ActionError::Conflicts(files)) = result else {
        panic!("{result:?}");
    };
    assert_eq!(files, [RepoPath::parse("a").unwrap()]);
    assert!(read(&repo, "a").contains("three\n"));
    assert_eq!(stashes(&repo), [one]);
}

#[test]
fn the_one_that_was_meant_is_dropped() {
    let repo = changed();
    stash(&repo, "First").unwrap();
    let first = stashes(&repo).remove(0);
    // By now it has another number.
    repo.write("a", "later\n");
    stash(&repo, "Second").unwrap();
    let drop = Action::DropStash(ConfirmedDrop::by_the_user(&first));
    act(&repo, &drop).unwrap();
    let left = stashes(&repo);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].message.as_deref(), Some("Second"));
    let again = act(&repo, &drop);
    assert!(matches!(again, Err(ActionError::NoStash)), "{again:?}");
    let gone = apply(&repo, &first);
    assert!(matches!(gone, Err(ActionError::NoStash)), "{gone:?}");
}

#[test]
fn a_submodule_stays_as_it_is() {
    let repo = changed();
    repo.git(&["init", "--quiet", "module"]);
    repo.write("module/b", "one\n");
    repo.git(&["-C", "module", "add", "b"]);
    repo.git(&["-C", "module", "commit", "--quiet", "-m", "Inner"]);
    repo.git(&["-c", "advice.addEmbeddedRepo=false", "add", "module"]);
    repo.git(&["commit", "--quiet", "-m", "Module"]);
    repo.write("module/b", "mine\n");
    repo.write("a", "four\n");
    stash(&repo, "").unwrap();
    assert_eq!(read(&repo, "a"), "two\n");
    assert_eq!(read(&repo, "module/b"), "mine\n");
    assert!(repo.at("module/.git").exists());
}

#[test]
fn what_git_does_not_know_is_never_replaced() {
    let repo = changed();
    stash(&repo, "").unwrap();
    let one = stashes(&repo).remove(0);
    // A folder is where the file was, and its content is ignored.
    repo.remove("a");
    repo.write("a/x.log", "secret\n");
    assert_in_the_way(stash(&repo, ""), "a/x.log");
    // Git would be able to put this aside, but not to bring it back.
    repo.rename("a/x.log", "a/new");
    assert_in_the_way(stash(&repo, ""), "a/new");
    // It would delete this for good.
    repo.git(&["init", "--quiet", "a"]);
    repo.git(&["-C", "a", "add", "new"]);
    for _ in 0..2 {
        let result = stash(&repo, "");
        assert!(
            matches!(result, Err(ActionError::InTheWay(_))),
            "{result:?}"
        );
        repo.git(&[
            "-C",
            "a",
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "Inner",
        ]);
    }
    assert_eq!(read(&repo, "a/new"), "secret\n");
    assert!(repo.at("a/.git").exists());
    repo.rename("a", "elsewhere");

    // The file is ignored by now, and has other content than the one that would come.
    repo.write(".git/info/exclude", "a\nelsewhere\n");
    repo.git(&["rm", "--quiet", "--cached", "a"]);
    repo.commit("Not any more");
    repo.write("a", "secret\n");
    assert_in_the_way(apply(&repo, &one), "a");
    assert_eq!(read(&repo, "a"), "secret\n");
}

#[test]
fn a_file_that_git_no_longer_knows_comes_back() {
    let repo = changed();
    repo.git(&["rm", "--quiet", "--cached", "--force", "a"]);
    // Ignored or not.
    for (ignored, wanted) in [("", "D  a\n?? a\n?? in/\n"), ("a\n", "D  a\n?? in/\n")] {
        repo.write(".git/info/exclude", ignored);
        stash(&repo, "").unwrap();
        assert_eq!(read(&repo, "a"), "one\n");
        apply(&repo, &stashes(&repo)[0]).unwrap();
        assert_eq!(read(&repo, "a"), "three\n");
        assert_eq!(status(&repo), wanted);
    }
}

#[test]
fn without_a_commit_there_is_nothing_to_go_back_to() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    let result = stash(&repo, "");
    assert!(matches!(result, Err(ActionError::NoCommit)), "{result:?}");
    assert_eq!(read(&repo, "a"), "one\n");
}

#[test]
fn nothing_is_replaced_where_git_puts_a_file_elsewhere() {
    let repo = Repo::new();
    for name in ["old/one", "old/two", "old/three", "both"] {
        repo.write(name, &format!("{name}\n").repeat(20));
    }
    repo.commit("First");
    repo.write("old/x.ig", "stashed\n");
    repo.remove("both");
    repo.write("both/in", "stashed\n");
    repo.git(&["add", "--all"]);
    stash(&repo, "").unwrap();
    let one = stashes(&repo).remove(0);
    // This is only staged, which counts as well.
    repo.git(&["mv", "old", "new"]);
    repo.write("both", "mine\n");
    repo.git(&["add", "both"]);
    repo.write(".git/info/exclude", "*.ig\n*~*\n");
    let apply = Action::ApplyStash(one.id);
    for path in ["new/x.ig", "both~Updated upstream"] {
        repo.write(path, "secret\n");
        assert_in_the_way(act(&repo, &apply), path);
        assert_eq!(read(&repo, path), "secret\n");
        repo.remove(path);
    }
    let result = act(&repo, &apply);
    assert!(
        matches!(result, Err(ActionError::Conflicts(_))),
        "{result:?}"
    );
    assert_eq!(read(&repo, "new/x.ig"), "stashed\n");
}
