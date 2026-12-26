//! Tests of writing files as they are staged.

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
    assert_fails(result, "a already exists");
    assert_eq!(content(&repo, "a"), "mine\n");
    assert_eq!(content(&repo, "c/mine"), "mine\n");
    // The others are there nevertheless.
    assert_eq!(content(&repo, "b"), "one\n");
    let result = act(&repo, &Action::Restore(paths(&["in/d"])));
    assert!(result.is_err());
    assert!(!repo.at("out/d").exists());
    let result = act(&repo, &Action::Restore(paths(&["nowhere"])));
    assert_fails(result, "nowhere");
}
