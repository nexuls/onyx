//! Tests with real repositories. Those that try to run something are in
//! `tests/hostile.rs`.

use onyx_testkit::{Repo, Tree};

use super::*;
use crate::HistoryOf;

fn git(repo: &Repo) -> Git {
    Git::find().unwrap().with_users_settings(repo.settings())
}

fn around(folder: &AbsPath, repo: &Repo) -> Option<Repository> {
    Repository::around(folder, &git(repo), &Control::default()).unwrap()
}

fn at(repo: &Repo, name: &str) -> AbsPath {
    AbsPath::parse(repo.at(name)).unwrap()
}

fn read(repo: &Repo, read: &Read) -> String {
    let repository = around(&repo.path(), repo).unwrap();
    let answer = repository.read(read, &Control::default()).unwrap();
    String::from_utf8(answer).unwrap()
}

#[test]
fn a_repository_is_found_from_any_folder_in_it() {
    let repo = Repo::new();
    // With a line break at the end, which git does not escape here.
    let name = if cfg!(windows) { "a/b" } else { "a/b\n" };
    repo.write(&format!("{name}/c.txt"), "");
    let root = repo.path().as_path().canonicalize().unwrap();
    for folder in [repo.path(), at(&repo, name)] {
        let found = around(&folder, &repo).unwrap();
        // Systems differ in how they write a resolved path.
        assert_eq!(found.root().as_path().canonicalize().unwrap(), root);
    }
    if !cfg!(windows) {
        let inner = at(&repo, name);
        repo.git(&["init", "--quiet", inner.as_path().to_str().unwrap()]);
        let found = around(&inner, &repo).unwrap();
        assert_eq!(found.root().as_path(), root.join(name));
    }
}

#[test]
fn where_there_is_no_repository_none_is_found() {
    let repo = Repo::new();
    repo.git(&["init", "--quiet", "--bare", "bare"]);
    let nothing = Tree::new(&[]);
    for folder in [nothing.path(), at(&repo, ".git"), at(&repo, "bare")] {
        assert_eq!(around(&folder, &repo), None, "{folder:?}");
    }
}

#[cfg(unix)]
#[test]
fn git_is_not_started_without_need() {
    let folder = Tree::new(&["a/"]);
    let missing = Git::at(folder.at("no git"));
    let find = |folder: &AbsPath| Repository::around(folder, &missing, &Control::default());
    assert_eq!(find(&folder.path()).unwrap(), None);
    // A link leads into a repository, though none is around the link.
    let repo = Repo::new();
    folder.link("link", repo.path().as_path().to_str().unwrap());
    let link = AbsPath::parse(folder.at("link")).unwrap();
    assert!(matches!(
        find(&link),
        Err(FindError::Git(GitError::Start(_)))
    ));
}

#[test]
fn a_repository_cannot_claim_folders_around_it() {
    let repo = Repo::new();
    repo.git(&["config", "core.worktree", "/"]);
    assert_eq!(around(&repo.path(), &repo), None);
}

#[test]
fn a_folder_that_is_gone_is_a_failure() {
    let repo = Repo::new();
    let result = Repository::around(&at(&repo, "gone"), &git(&repo), &Control::default());
    assert!(matches!(
        result,
        Err(FindError::Git(GitError::Failed { .. }))
    ));
}

#[test]
fn worktrees_and_submodules_are_repositories() {
    let repo = Repo::new();
    repo.commit("First");
    repo.git(&["worktree", "add", "--quiet", "tree"]);
    let path = repo.path();
    let path = path.as_path().to_str().unwrap();
    let from_disk = "protocol.file.allow=always";
    repo.git(&[
        "-c",
        from_disk,
        "submodule",
        "--quiet",
        "add",
        path,
        "module",
    ]);
    for name in ["tree", "module"] {
        let found = around(&at(&repo, name), &repo).unwrap();
        assert!(found.root().as_path().ends_with(name));
        assert!(found.read(&Read::Status, &Control::default()).is_ok());
        // Each has a state of its own, kept elsewhere.
        assert_eq!(found.unfinished(&Control::default()).unwrap(), None);
        repo.git(&["-C", name, "bisect", "start"]);
        let state = found.unfinished(&Control::default()).unwrap();
        assert_eq!(state, Some(crate::Unfinished::Bisect));
    }
}

#[test]
fn an_empty_repository_can_be_read() {
    let repo = Repo::new();
    let history = Read::History(HistoryOf::CurrentBranch);
    for question in [Read::Status, Read::Unstaged, Read::Staged, history] {
        let answer = read(&repo, &question);
        assert_eq!(answer.is_empty(), question != Read::Status, "{question:?}");
    }
}

#[test]
fn every_question_is_answered() {
    let repo = Repo::new();
    repo.write("a.txt", "one\n");
    repo.commit("First");
    repo.write("a.txt", "two\n");
    repo.commit("Second");
    let id = repo.git(&["rev-parse", "HEAD"]);
    let id = crate::CommitId::parse(id.trim_ascii()).unwrap();
    repo.write("a.txt", "three\n");
    repo.git(&["add", "a.txt"]);
    repo.write("a.txt", "four\n");
    // Defaults of the user, which would change the format.
    for setting in ["diff.noprefix", "diff.mnemonicPrefix", "log.showSignature"] {
        repo.git(&["config", setting, "true"]);
    }
    repo.git(&["config", "color.ui", "always"]);

    assert!(read(&repo, &Read::Status).contains("\u{0}1 MM "));
    let diffs = [
        (Read::Commit(id.clone()), "-one\n+two\n"),
        (Read::Staged, "-two\n+three\n"),
        (Read::Unstaged, "-three\n+four\n"),
    ];
    for (question, lines) in diffs {
        let answer = read(&repo, &question);
        assert!(
            answer.starts_with("diff --git a/a.txt b/a.txt\n"),
            "{answer}"
        );
        assert!(answer.ends_with(lines), "{answer}");
    }
    let history = read(&repo, &Read::History(HistoryOf::AllBranches));
    let fields: Vec<_> = history.split('\0').collect();
    assert_eq!(fields[0], id.as_str());
    let wanted = ["Ada", "ada@example.invalid", "1767323045", "Second"];
    assert_eq!(fields[2..6], wanted);
    assert_eq!(fields[6], "HEAD -> refs/heads/main");
}

#[test]
fn reading_leaves_the_index_alone() {
    let repo = Repo::new();
    repo.write("a.txt", "one\n");
    repo.commit("First");
    // Git would note the new time of the file.
    repo.write("a.txt", "one\n");
    let before = std::fs::read(repo.at(".git/index")).unwrap();
    read(&repo, &Read::Status);
    assert_eq!(std::fs::read(repo.at(".git/index")).unwrap(), before);
}

#[test]
fn a_repository_that_is_gone_is_not_mistaken_for_the_one_around_it() {
    let repo = Repo::new();
    repo.git(&["init", "--quiet", "inner"]);
    let inner = around(&at(&repo, "inner"), &repo).unwrap();
    let control = Control::default();
    assert!(inner.status(&control).is_ok());
    repo.rename("inner/.git", "inner/gone");
    assert!(matches!(
        inner.status(&control),
        Err(GitError::Failed { .. })
    ));
    assert!(inner.unfinished(&control).is_err());
}

#[test]
fn a_repository_that_is_gone_is_called_so() {
    let repo = Repo::new();
    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let control = Control::default();
    let found = Repository::around(&repo.path(), &git, &control).unwrap();
    repo.rename(".git", "elsewhere");
    let result = found.unwrap().diff(&DiffOf::Current, &control);
    let Err(GitError::Failed { words }) = result else {
        panic!("{result:?}");
    };
    // Not everything that comparing two files without one could do.
    assert!(words.starts_with("fatal: not a git repository"), "{words}");
}
