//! Tests of the actions with real repositories, and servers that are folders.

use onyx_jobs::Control;
use onyx_testkit::Repo;

use super::*;
use crate::{BranchName, CommitId, Git, GitError, Programs, Repository};

mod amending;
mod branches;
mod lines;
mod merging;
mod restoring;
mod servers;
mod stashing;

fn found(repo: &Repo) -> Repository {
    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let found = Repository::around(&repo.path(), &git, &Control::default());
    found.unwrap().unwrap()
}

fn act(repo: &Repo, action: &Action) -> Result<(), ActionError> {
    let act = found(repo).act(action, &Programs::default(), |_| {}, &Control::default());
    act.map(drop)
}

fn git(repo: &Repo, arguments: &[&str]) -> String {
    let answer = String::from_utf8(repo.git(arguments)).unwrap();
    answer.trim_end().to_owned()
}

fn paths(names: &[&str]) -> NonEmpty<RepoPath> {
    let paths = names.iter().map(|name| RepoPath::parse(name).unwrap());
    NonEmpty::from_items(paths).unwrap()
}

fn commit(text: &str) -> Action {
    Action::Commit(Message::parse(text).unwrap())
}

#[track_caller]
fn assert_fails(result: Result<(), ActionError>, words: &str) {
    match result {
        Err(ActionError::Git(GitError::Failed { words: said })) if said.contains(words) => {}
        other => panic!("{other:?}"),
    }
}

#[track_caller]
fn assert_in_the_way(result: Result<(), ActionError>, path: &str) {
    match result {
        Err(ActionError::InTheWay(there)) if there == [RepoPath::parse(path).unwrap()] => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn files_are_staged_and_unstaged() {
    let repo = Repo::new();
    // In a new repository there is no commit to go back to.
    for name in ["a", "*", "folder/b", "caf\u{e9} \n"] {
        repo.write(name, "one\n");
    }
    act(&repo, &Action::Stage(paths(&["*"]))).unwrap();
    assert_eq!(git(&repo, &["ls-files"]), "*", "a name, not a pattern");
    act(&repo, &Action::Unstage(paths(&["*"]))).unwrap();
    assert_eq!(git(&repo, &["ls-files"]), "");

    repo.commit("First");
    let index = git(&repo, &["ls-files", "--stage"]);
    repo.write("a", "two\n");
    repo.git(&["mv", "folder/b", "folder/c"]);
    repo.git(&["reset", "--quiet"]);
    let all = paths(&["a", "folder/b", "folder/c", "caf\u{e9} \n"]);
    act(&repo, &Action::Stage(all.clone())).unwrap();
    assert_eq!(
        git(&repo, &["status", "--porcelain"]),
        "M  a\nR  folder/b -> folder/c"
    );
    act(&repo, &Action::Unstage(all)).unwrap();
    assert_eq!(git(&repo, &["ls-files", "--stage"]), index);
    assert_eq!(std::fs::read(repo.at("a")).unwrap(), b"two\n");
    // A folder in which git knows nothing.
    act(&repo, &Action::Stage(paths(&["folder"]))).unwrap();
    assert_eq!(git(&repo, &["diff", "--cached", "--name-only"]), "folder/c");
}

#[test]
fn a_known_file_in_an_ignored_folder_is_staged() {
    let repo = Repo::new();
    for name in ["in/a", "in/b", "in/c"] {
        repo.write(name, "one\n");
    }
    repo.commit("First");
    repo.write(".git/info/exclude", "in\n");
    repo.write("in/a", "two\n");
    repo.write("in/new", "one\n");
    repo.write("new", "new\n");
    repo.remove("in/b");
    act(&repo, &Action::Stage(paths(&["in/a", "in/b", "new"]))).unwrap();
    assert_eq!(
        git(&repo, &["status", "--porcelain"]),
        "M  in/a\nD  in/b\nA  new"
    );
}

#[test]
fn a_submodule_is_staged_with_its_new_commit() {
    let repo = Repo::new();
    for path in ["top", "folder/deep"] {
        repo.write(&format!("{path}/a"), "one\n");
        repo.git(&["init", "--quiet", path]);
        repo.git(&["-C", path, "add", "a"]);
        repo.git(&["-C", path, "commit", "--quiet", "-m", "Inner"]);
    }
    let staged = |path| git(&repo, &["rev-parse", &format!(":{path}")]);
    let inner = |path| git(&repo, &["-C", path, "rev-parse", "HEAD"]);
    let both = paths(&["top", "folder"]);
    act(&repo, &Action::Stage(both.clone())).unwrap();
    repo.commit("First");
    for path in ["top", "folder/deep"] {
        assert_eq!(staged(path), inner(path));
        repo.git(&[
            "-C",
            path,
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "More",
        ]);
    }
    repo.write("folder/b", "one\n");
    repo.write("other", "one\n");
    act(&repo, &Action::Stage(paths(&["top"]))).unwrap();
    assert_eq!(
        git(&repo, &["status", "--porcelain"]),
        " M folder/deep\nM  top\n?? folder/b\n?? other"
    );
    act(&repo, &Action::Stage(both)).unwrap();
    assert_eq!(staged("folder/deep"), inner("folder/deep"));
    assert_eq!(git(&repo, &["ls-files", "--others"]), "other");
}

#[test]
fn a_commit_has_exactly_the_message_and_what_was_staged() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.write("b", "one\n");
    // Settings that would change the message or wait for an editor.
    repo.git(&["config", "commit.cleanup", "strip"]);
    repo.git(&["config", "i18n.commitEncoding", "ISO-8859-1"]);
    act(&repo, &Action::Stage(paths(&["a"]))).unwrap();
    act(&repo, &commit("Größe → 1\n\n# Not a comment\n\n\n- x")).unwrap();
    assert_eq!(
        git(&repo, &["log", "--format=%B", "--encoding=UTF-8"]).trim_end(),
        "Größe → 1\n\n# Not a comment\n\n- x"
    );
    assert_eq!(git(&repo, &["status", "--porcelain"]), "?? b");
    // It says so on the stream that is not for errors.
    assert_fails(act(&repo, &commit("Again")), "b");
    assert_eq!(git(&repo, &["rev-list", "--count", "HEAD"]), "1");
}

#[test]
fn hooks_run_only_after_they_were_accepted() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.git(&["add", "a"]);
    repo.script(
        ".git/hooks/pre-commit",
        "echo > ran; echo 'too long' ; exit 1",
    );
    let Err(ActionError::Unknown(programs)) = act(&repo, &commit("First")) else {
        panic!("nobody was asked");
    };
    assert!(!repo.at("ran").exists());
    let accepted =
        |action: &Action| found(&repo).act(action, &programs, |_| {}, &Control::default());
    assert_fails(accepted(&commit("First")).map(drop), "too long");
    assert!(repo.at("ran").exists());
    assert!(!repo.try_git(&["rev-parse", "HEAD"]).status.success());
    // One more program is a new question.
    repo.git(&["config", "core.sshCommand", "ssh"]);
    let result = accepted(&commit("First"));
    assert!(matches!(result, Err(ActionError::Unknown(_))));
}

#[test]
fn a_job_tells_when_it_is_over() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    let (sender, answer) = std::sync::mpsc::channel();
    let action = Action::Stage(paths(&["a"]));
    let done = move |result: Result<String, ActionError>| sender.send(result.is_ok()).unwrap();
    // Dropping it changes nothing.
    drop(Job::start(
        found(&repo),
        action,
        Programs::default(),
        |_| {},
        done,
    ));
    assert_eq!(answer.recv(), Ok(true));
    assert_eq!(git(&repo, &["ls-files"]), "a");
}
