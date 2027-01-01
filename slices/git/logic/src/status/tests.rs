//! Tests of [`Status`], mostly against real repositories.

use onyx_core::{Mark, Marks};
use onyx_jobs::Control;
use onyx_testkit::Repo;
use proptest::prelude::*;

use super::*;
use crate::{Git, GitError, Repository};

fn status(repo: &Repo) -> Status {
    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let control = Control::default();
    let repository = Repository::around(&repo.path(), &git, &control).unwrap();
    repository.unwrap().status(&control).unwrap()
}

fn path(text: &str) -> RepoPath {
    RepoPath::parse(text).unwrap()
}

fn changes(repo: &Repo) -> Vec<(RepoPath, ChangeKind)> {
    let changes = status(repo).changes.into_iter();
    changes.map(|change| (change.path, change.kind)).collect()
}

fn branch(text: &str) -> BranchName {
    BranchName::parse(text).unwrap()
}

#[test]
fn a_new_repository_has_a_branch_without_commits() {
    let head = status(&Repo::new()).head;
    let name = branch("main");
    assert!(
        matches!(head, Head::Branch { name: found, tip: None, upstream: None } if found == name)
    );
}

#[test]
fn every_kind_of_change_is_understood() {
    use ChangeKind::{Both, NewFile, NewFolder, Staged};

    let repo = Repo::new();
    for name in ["both", "gone", "old name", "link", "same"] {
        repo.write(name, &format!("some lines\nof {name}\n"));
    }
    repo.write(".gitignore", "ignored\n");
    repo.commit("First");
    repo.write("both", "1");
    repo.write("added", "");
    repo.git(&["mv", "old name", "new name"]);
    repo.git(&["add", "both", "added"]);
    repo.write("both", "2");
    repo.write("ignored", "");
    repo.write("folder/a", "");
    repo.write("folder/in/b", "");
    repo.git(&["init", "--quiet", "other"]);
    repo.write("other/c", "");
    // Windows drops spaces at the end of names.
    let spaces = if cfg!(windows) { " file" } else { " file " };
    repo.write(spaces, "");
    repo.git(&["update-index", "--force-remove", "gone"]);
    // Git ignores the settings of the repository for this.
    repo.git(&["config", "status.renames", "false"]);
    repo.git(&["config", "status.showUntrackedFiles", "no"]);

    let twice = Both {
        staged: Edit::Modified,
        unstaged: Edit::Modified,
    };
    let wanted = [
        ("added", Staged(Edit::Added)),
        ("both", twice),
        ("gone", Staged(Edit::Deleted)),
        ("new name", Staged(Edit::Renamed(path("old name")))),
        (spaces, NewFile),
        ("folder/a", NewFile),
        ("folder/in/b", NewFile),
        // Only removed from the index.
        ("gone", NewFile),
        // What is in another repository is its own business.
        ("other", NewFolder),
    ];
    assert_eq!(
        changes(&repo),
        wanted.map(|(name, kind)| (path(name), kind))
    );
}

#[test]
fn what_is_ignored_is_told_once_for_a_whole_folder() {
    let repo = Repo::new();
    repo.write(".gitignore", "build/\n*.log\n/kept/\n");
    repo.write("kept/known", "");
    repo.git(&["add", "--force", "kept/known"]);
    for name in ["build/a", "build/in/b", "src/c.log", "kept/new", "src/d"] {
        repo.write(name, "");
    }
    let status = status(&repo);
    // A file that git knows is never ignored, and so its folder is not either.
    let wanted = ["build", "kept/new", "src/c.log"].map(path);
    assert_eq!(status.ignored, wanted);
    let marks = Marks::new(status.marks().into(), repo.path(), "".into());
    let ignores = |name| marks.ignores(&path(name).in_folder(&repo.path()));
    assert!(ignores("build/in/b") && !ignores("kept/known") && !ignores("src"));
}

#[test]
fn changes_that_are_not_staged_are_told_apart() {
    let repo = Repo::new();
    repo.write("a", "one");
    repo.commit("First");
    repo.write("a", "other");
    repo.write("b", "");
    repo.git(&["add", "--intent-to-add", "b"]);
    let wanted = [("a", Edit::Modified), ("b", Edit::Added)];
    let wanted = wanted.map(|(name, edit)| (path(name), ChangeKind::Unstaged(edit)));
    assert_eq!(changes(&repo), wanted);
}

#[test]
fn the_distance_to_the_upstream_is_known() {
    let origin = Repo::new();
    origin.commit("First");
    let repo = Repo::new();
    let url = origin.path();
    repo.git(&["remote", "add", "origin", url.as_path().to_str().unwrap()]);
    repo.git(&["fetch", "--quiet", "origin"]);
    repo.git(&["reset", "--quiet", "--hard", "origin/main"]);
    repo.git(&["branch", "--quiet", "--set-upstream-to=origin/main"]);
    repo.git(&["config", "status.aheadBehind", "false"]);
    origin.commit("Theirs");
    for message in ["Ours", "And ours"] {
        repo.commit(message);
    }
    repo.git(&["fetch", "--quiet"]);
    let upstream = |distance| {
        Some(Upstream {
            name: branch("origin/main"),
            distance,
        })
    };
    let found = |repo| match status(repo).head {
        Head::Branch { upstream, .. } => upstream,
        Head::Detached(_) => None,
    };
    assert_eq!(
        found(&repo),
        upstream(Some(Distance {
            ahead: 2,
            behind: 1
        }))
    );
    repo.git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    assert_eq!(found(&repo), upstream(None));

    repo.write("a", "");
    repo.git(&["stash", "--quiet", "--include-untracked"]);
    repo.git(&["checkout", "--quiet", "--detach"]);
    let status = status(&repo);
    assert_eq!(status.stashes, 1);
    let id = CommitId::parse(repo.git(&["rev-parse", "HEAD"]).trim_ascii()).unwrap();
    assert_eq!(status.head, Head::Detached(id));
}

#[test]
fn conflicts_say_what_both_sides_did() {
    let repo = Repo::new();
    for name in ["changed", "theirs gone", "ours gone"] {
        repo.write(name, "one\n");
    }
    repo.commit("First");
    repo.git(&["switch", "--quiet", "--create", "side"]);
    let edit = |removed, content| {
        repo.git(&["rm", "--quiet", removed]);
        for name in ["changed", "theirs gone", "ours gone", "new"] {
            if name != removed {
                repo.write(name, content);
            }
        }
    };
    edit("theirs gone", "two\n");
    repo.commit("Theirs");
    repo.git(&["switch", "--quiet", "main"]);
    edit("ours gone", "six\n");
    repo.commit("Ours");
    assert!(!repo.try_git(&["merge", "side"]).status.success());
    let wanted = [
        ("changed", Conflict::BothModified),
        ("new", Conflict::BothAdded),
        ("ours gone", Conflict::DeletedByUs),
        ("theirs gone", Conflict::DeletedByThem),
    ];
    let wanted = wanted.map(|(name, conflict)| (path(name), ChangeKind::Conflict(conflict)));
    assert_eq!(changes(&repo), wanted);
}

#[test]
fn incomplete_answers_are_refused() {
    let id = "a".repeat(40);
    let head = format!("# branch.oid {id}\0# branch.head main\0");
    let new = format!("{head}# branch.new thing\0? a\0");
    assert_eq!(Status::parse(new.as_bytes()).unwrap().changes.len(), 1);
    let modes = "N... 100644 100644 100644";
    for rest in [
        "? a",
        "! ../a\0",
        "? ../a\0",
        "x a\0",
        "?\0",
        "1 M. N... a\0",
        &format!("1 .. {modes} {id} {id} a\0"),
        &format!("1 X. {modes} {id} {id} a\0"),
        // The old path is missing.
        &format!("2 R. {modes} {id} {id} R100 a\0"),
        "# branch.ab 1 2\0",
    ] {
        let answer = format!("{head}{rest}");
        let result = Status::parse(answer.as_bytes());
        assert!(matches!(result, Err(GitError::Misunderstood)), "{rest:?}");
    }
    for answer in ["", "\0", "# branch.head main\0", "? a\0"] {
        assert!(Status::parse(answer.as_bytes()).is_err(), "{answer:?}");
    }
}

proptest! {
    #[test]
    fn nothing_that_git_could_write_ends_the_program(
        parts in prop::collection::vec("[12u?!#] ?(R\\.|UU|branch\\.ab|N\\.\\.\\.|[+0-9a/ -]{0,6})( [0-9a.]{0,4}){0,10}", 0..5)
    ) {
        let _ = Status::parse((parts.join("\0") + "\0").as_bytes());
    }
}

#[test]
fn files_that_are_there_get_a_mark_and_folders_tell_of_the_others() {
    let repo = Repo::new();
    for name in ["from/old", "gone/a", "twice/a", "kept/a", "same/a", "to/a"] {
        repo.write(name, &format!("some lines\nof {name}\n"));
    }
    repo.commit("First");
    repo.git(&["mv", "from/old", "to/new"]);
    repo.git(&["rm", "--quiet", "gone/a"]);
    repo.git(&["rm", "--quiet", "--cached", "kept/a"]);
    repo.write("twice/a", "1");
    repo.write("twice/b", "1");
    repo.git(&["add", "twice"]);
    repo.write("twice/b", "2");
    repo.rename("twice/a", ".git/away");
    repo.write("folder/a", "");

    let marks = Marks::new(status(&repo).marks().into(), repo.path(), "".into());
    for (name, mark) in [
        ("from", Some(Mark::Inside)),
        ("to", Some(Mark::Inside)),
        ("to/new", Some(Mark::Renamed)),
        ("gone", Some(Mark::Inside)),
        ("gone/a", None),
        ("kept/a", Some(Mark::New)),
        ("twice/a", None),
        ("twice/b", Some(Mark::Added)),
        ("folder", Some(Mark::Inside)),
        ("folder/a", Some(Mark::New)),
        ("same", None),
    ] {
        assert_eq!(
            marks.of(&path(name).in_folder(&repo.path())),
            mark,
            "{name}"
        );
    }
}
