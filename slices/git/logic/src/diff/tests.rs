//! Diffs of real repositories, and answers that git would never give.

use onyx_jobs::Control;
use onyx_testkit::Repo;
use proptest::prelude::*;

use super::*;
use crate::{Area, Extent, Git, Repository, Status};
use onyx_core::Mark;

fn diff(repo: &Repo, of: &DiffOf) -> Diff {
    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let control = Control::default();
    let found = Repository::around(&repo.path(), &git, &control);
    found.unwrap().unwrap().diff(of, &control).unwrap()
}

fn staged(repo: &Repo) -> Diff {
    repo.git(&["add", "--all"]);
    diff(repo, &DiffOf::Current)
}

fn path(path: &str) -> RepoPath {
    RepoPath::parse(path).unwrap()
}

/// The sheet of a file with these hunks.
pub(super) fn sheet(hunks: &str) -> Sheet {
    let answer = format!("diff --git a/a b/a\n{hunks}");
    let diff = Diff::parse(answer.as_bytes()).unwrap();
    let Content::Text(patch) = &diff.files[0].content else {
        // Without hunks there is no text.
        let (lines, hunks) = (Vec::new(), Vec::new());
        return Sheet {
            lines,
            hunks,
            tab: 4,
        };
    };
    Sheet::new(patch)
}

/// The lines of a file as a person would write them down.
fn written(file: &FileDiff) -> Vec<String> {
    let Content::Text(patch) = &file.content else {
        panic!("no text: {file:?}");
    };
    let lines = patch.hunks().iter().flat_map(|hunk| &hunk.lines);
    lines
        .map(|line| {
            let text = patch.text(line).escape_ascii();
            let end = if line.ended { "" } else { "|" };
            match line.side {
                Side::Old(old) => format!("{old}- {text}{end}"),
                Side::New(new) => format!("{new}+ {text}{end}"),
                Side::Both { old, new } => format!("{old}/{new} {text}{end}"),
            }
        })
        .collect()
}

#[test]
fn lines_keep_their_bytes_and_numbers() {
    let repo = Repo::new();
    repo.write("a b.txt", "fn head() {\n1\n2\n3\n4\n\n-- x\nlast");
    repo.commit("First");
    repo.write("a b.txt", "fn head() {\n1\n2\n3\n4\n\n++ y\r\nlast\n");
    // Some like it without spaces at the end of lines.
    repo.git(&["config", "diff.suppressBlankEmpty", "true"]);
    let diff = staged(&repo);
    let [file] = &diff.files[..] else {
        panic!("{diff:?}")
    };
    assert_eq!(file.path, path("a b.txt"));
    assert_eq!(file.edit, Edit::Modified);
    assert_eq!((file.mode, file.mode_before), (Some(Mode::File), None));
    assert_eq!(
        written(file),
        [
            "4/4 3",
            "5/5 4",
            "6/6 ",
            "7- -- x",
            "8- last|",
            "7+ ++ y\\r",
            "8+ last"
        ]
    );
    let Content::Text(patch) = &file.content else {
        unreachable!()
    };
    assert_eq!(patch.heading(&patch.hunks()[0]), b"fn head() {");
    let both = Counts {
        added: 2,
        removed: 2,
    };
    assert_eq!(diff.counts(), both);
}

// Windows allows no quotes in names.
#[cfg(unix)]
#[test]
fn files_come_and_go() {
    let repo = Repo::new();
    let long = "a\nb\nc\nd\ne\nf\ng\nh\n";
    repo.write("old", long);
    repo.write("gone", "x\n");
    repo.commit("First");
    repo.git(&["rm", "--quiet", "old"]);
    repo.write("with \"quotes\" b/ü", long);
    repo.git(&["rm", "--quiet", "gone"]);
    repo.write("new", "");
    let diff = staged(&repo);
    let seen = diff.files.iter().map(|file| (&file.path, &file.edit));
    let renamed = path("with \"quotes\" b/ü");
    assert_eq!(
        seen.collect::<Vec<_>>(),
        [
            (&path("gone"), &Edit::Deleted),
            (&path("new"), &Edit::Added),
            (&renamed, &Edit::Renamed(path("old"))),
        ]
    );
    assert_eq!(written(&diff.files[0]), ["1- x"]);
    assert_eq!(diff.files[2].content, Content::Same);
    assert_eq!(diff.files[1].content, Content::Same);
}

#[cfg(unix)]
#[test]
fn permissions_links_and_programs_are_told_apart() {
    let repo = Repo::new();
    repo.write("run", "x\n");
    repo.write("link", "x\n");
    repo.write("binary", "\0a");
    repo.commit("First");
    repo.script("run", "x");
    repo.git(&["rm", "--quiet", "link"]);
    std::os::unix::fs::symlink("run", repo.at("link")).unwrap();
    repo.write("binary", "\0b");
    let files = staged(&repo).files;
    assert_eq!(files[0].content, Content::Binary);
    // A file that becomes a link is another file.
    let link = |file: &FileDiff| (file.path.clone(), file.edit.clone(), file.mode);
    assert_eq!(
        link(&files[1]),
        (path("link"), Edit::Deleted, Some(Mode::File))
    );
    assert_eq!(
        link(&files[2]),
        (path("link"), Edit::Added, Some(Mode::Link))
    );
    assert_eq!(written(&files[2]), ["1+ run|"]);
    assert_eq!(files[3].mode, Some(Mode::Program));
    assert_eq!(files[3].mode_before, Some(Mode::File));
}

#[test]
fn a_submodule_is_another_commit() {
    let repo = Repo::new();
    repo.git(&["init", "--quiet", "sub"]);
    let commit = || {
        repo.git(&["-C", "sub", "commit", "--quiet", "--allow-empty", "-m", "x"]);
        let id = repo.git(&["-C", "sub", "rev-parse", "HEAD"]);
        CommitId::parse(id.trim_ascii()).unwrap()
    };
    let old = commit();
    repo.git(&["-c", "advice.addEmbeddedRepo=false", "add", "sub"]);
    repo.git(&["commit", "--quiet", "-m", "First"]);
    let new = commit();
    let diff = diff(&repo, &DiffOf::Current);
    assert_eq!(diff.files[0].mode, Some(Mode::Submodule));
    let (old, new) = (Some(old), Some(new));
    assert_eq!(diff.files[0].content, Content::Submodule { old, new });
}

#[cfg(unix)]
#[test]
fn a_conflict_is_named_and_cannot_pose_as_another_file() {
    let repo = Repo::new();
    // Git writes this path as it is into a note about the conflict.
    let name = "a\ndiff --git a_x b_x";
    repo.write(name, "one\n");
    repo.commit("First");
    repo.git(&["switch", "--quiet", "--create", "side"]);
    repo.write(name, "two\n");
    repo.commit("Second");
    repo.git(&["switch", "--quiet", "main"]);
    repo.write(name, "six\n");
    repo.commit("Third");
    assert!(!repo.try_git(&["merge", "side"]).status.success());
    let diff = diff(&repo, &DiffOf::Current);
    assert_eq!(diff.files[0].path, path(name));
    assert_eq!(diff.files[0].content, Content::Conflict);
    assert_eq!((diff.files.len(), diff.staged), (1, Some(0)));
}

#[test]
fn current_changes_are_staged_ones_then_others_then_new_files() {
    let repo = Repo::new();
    // Before the first commit there is nothing to compare with.
    repo.write("a", "one\n");
    repo.git(&["add", "a"]);
    repo.write("a", "two\n");
    repo.write(".gitignore", "b\n");
    repo.write("b", "ignored\n");
    repo.write("new/c", "three\n");
    repo.git(&["init", "--quiet", "inner"]);
    repo.write("inner/d", "elsewhere\n");
    let diff = diff(&repo, &DiffOf::Current);
    let listed = diff.changed();
    let listed: Vec<_> = listed
        .iter()
        .map(|file| (file.path.clone(), file.area, file.mark))
        .collect();
    let new = Some(Mark::New);
    assert_eq!(
        listed,
        [
            (path("a"), Area::Staged, Some(Mark::Added)),
            (path("a"), Area::Files, Some(Mark::Changed)),
            (path(".gitignore"), Area::Files, new),
            (path("inner"), Area::Files, new),
            (path("new/c"), Area::Files, new),
        ]
    );
    assert_eq!(written(&diff.files[0]), ["1+ one"]);
    assert_eq!(written(&diff.files[1]), ["1- one", "1+ two"]);
    assert_eq!(written(&diff.files[4]), ["1+ three"]);
    let only = |path| {
        let only = diff.clone().only(&RepoPath::parse(path).unwrap());
        (only.files.len(), only.staged)
    };
    assert_eq!(only("a"), (2, Some(1)));
    assert_eq!(only("new"), (1, Some(0)));

    // The status knows the same, but not what is in the other repository.
    let all = "--untracked-files=all";
    let status = Status::parse(&repo.git(&["status", "--porcelain=v2", "-z", "--branch", all]));
    let status = status.unwrap().changed();
    let folder = status.iter().find(|line| line.extent == Extent::Folder);
    assert_eq!(folder.unwrap().path, path("inner"));
    assert!(status.iter().any(|line| line.path == path("new/c")));
    assert_eq!(
        (status[0].area, status[1].area),
        (Area::Staged, Area::Files)
    );
}

#[test]
fn a_commit_is_compared_with_its_first_parent() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    repo.write("a", "two\n");
    repo.commit("Second");
    let id = CommitId::parse(repo.git(&["rev-parse", "HEAD"]).trim_ascii()).unwrap();
    let files = diff(&repo, &DiffOf::Commit(id)).files;
    assert_eq!(written(&files[0]), ["1- one", "1+ two"]);
}

#[test]
fn an_answer_that_is_cut_off_is_refused() {
    let answer = "diff --git a/a b/a\nindex 1..2 100644\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-x\n+y\n";
    assert!(Diff::parse(answer.as_bytes()).is_ok());
    // Without its last lines it can still be a file with less in it.
    for end in 60..answer.len() {
        assert!(Diff::parse(&answer.as_bytes()[..end]).is_err(), "{end}");
    }
    for broken in [
        "x\n",
        "diff --git a/../a b/../a\n",
        "diff --git a/a b/a\nold mode 1\n",
        "diff --git a/a b/a\n@@ -1 +1 @@\n x\n x\n",
        "diff --git a/a b/a\n@@ -4294967295,2 +1 @@\n-x\n-y\n",
    ] {
        assert!(Diff::parse(broken.as_bytes()).is_err(), "{broken}");
    }
}

proptest! {
    #[test]
    fn no_answer_is_a_reason_to_stop(
        lines in prop::collection::vec(prop_oneof![
            Just("diff --git a/a b/a"), Just("diff --git \"a/a\" b/a"), Just("diff --cc a"),
            Just("--- a/a"), Just("+++ /dev/null"), Just("rename from a"),
            Just("@@ -1,2 +1 @@ x"), Just("@@ -0,0 +1 @@"), Just("@@ @@"), Just("@@ -1 @@"),
            Just(" x"), Just("-x"), Just("+x"), Just(""), Just("\\ x"),
            Just("index 1..2 160000"), Just("-Subproject commit x"),
        ], 0..12)
    ) {
        let _ = Diff::parse((lines.join("\n") + "\n").as_bytes());
    }
}
