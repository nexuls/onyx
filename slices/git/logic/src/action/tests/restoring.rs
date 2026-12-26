//! Tests of writing files as they are staged.

use onyx_core::AbsPath;
use onyx_fs::ChangeError;

use super::*;

fn content(repo: &Repo, name: &str) -> String {
    std::fs::read_to_string(repo.at(name)).unwrap()
}

#[test]
fn files_come_back_as_they_are_staged() {
    let repo = Repo::new();
    let strange = "caf\u{e9} * \n";
    for name in ["a", "folder/deep/b", strange] {
        repo.write(name, "one\n");
    }
    repo.script("run", "true");
    std::os::unix::fs::symlink("a", repo.at("link")).unwrap();
    repo.commit("First");
    repo.write("a", "two\n");
    repo.git(&["add", "a"]);
    let names = ["a", "folder/deep/b", strange, "run", "link"];
    for name in names {
        repo.remove(name);
    }
    repo.remove("folder");
    act(&repo, &Action::Restore(paths(&names))).unwrap();
    // The index counts, not the last commit.
    assert_eq!(content(&repo, "a"), "two\n");
    assert_eq!(git(&repo, &["status", "--porcelain"]), "M  a");
    assert_eq!(
        std::fs::read_link(repo.at("link")).unwrap().as_os_str(),
        "a"
    );
}

#[test]
fn nothing_that_is_there_is_replaced() {
    let repo = Repo::new();
    for name in ["a", "b", "c", "in/d"] {
        repo.write(name, "one\n");
    }
    repo.commit("First");
    repo.write("a", "mine\n");
    repo.remove("b");
    // A folder has taken the name of a file, and a link the name of a folder.
    repo.remove("c");
    repo.write("c/mine", "mine\n");
    repo.rename("in", "out");
    std::os::unix::fs::symlink("out", repo.at("in")).unwrap();
    repo.remove("out/d");

    let result = act(&repo, &Action::Restore(paths(&["a", "b", "c"])));
    // It tells of the first one.
    let Err(ActionError::NotPlaced { path, error }) = result else {
        panic!("{result:?}");
    };
    assert_eq!(path, "a");
    assert!(matches!(error, ChangeError::Exists), "{error:?}");
    assert_eq!(content(&repo, "a"), "mine\n");
    assert_eq!(content(&repo, "c/mine"), "mine\n");
    // The others are there nevertheless.
    assert_eq!(content(&repo, "b"), "one\n");
    let result = act(&repo, &Action::Restore(paths(&["in/d"])));
    assert!(result.is_err());
    assert!(!repo.at("out/d").exists());
    let result = act(&repo, &Action::Restore(paths(&["nowhere"])));
    assert_fails(result, "nowhere");
    assert_eq!(leftovers(&repo), 0);
}

/// How many of our own folders are still in `.git`.
fn leftovers(repo: &Repo) -> usize {
    let entries = std::fs::read_dir(repo.at(".git")).unwrap().flatten();
    let names = entries.map(|entry| entry.file_name());
    names
        .filter(|name| name.to_string_lossy().starts_with("onyx-"))
        .count()
}

#[test]
fn a_full_drive_leaves_no_half_files() {
    let repo = Repo::new();
    repo.write("big", &"0123456789".repeat(20_000));
    repo.write("in/small", "one\n");
    // The system refuses to let a file grow, as it does when no room is left.
    repo.script(".git/full", "trap '' XFSZ\nulimit -f 64\nexec git \"$@\"");
    repo.commit("First");
    repo.remove("big");
    repo.remove("in");
    let full = found(&repo).with_git(Git::at(repo.at(".git/full")));
    let files = Action::Restore(paths(&["big", "in/small"]));
    let result = full.act_alone(&files, &Programs::default());
    assert_fails(result.map(drop), "big");
    assert!(!repo.at("big").exists());
    assert!(!repo.at("in").exists());
    assert_eq!(leftovers(&repo), 0);
}

#[test]
fn a_further_worktree_gets_its_files_back() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    repo.git(&["worktree", "add", "--quiet", "further"]);
    repo.remove("further/a");
    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let folder = AbsPath::parse(repo.at("further")).unwrap();
    let further = Repository::around(&folder, &git, &Control::default());
    let further = further.unwrap().unwrap();
    let files = Action::Restore(paths(&["a"]));
    further.act_alone(&files, &Programs::default()).unwrap();
    assert_eq!(content(&repo, "further/a"), "one\n");
}
