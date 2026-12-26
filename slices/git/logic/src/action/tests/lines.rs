//! Tests of staging single lines. The files are never touched, and the index always gets
//! exactly what was chosen.

use std::sync::Arc;

use proptest::prelude::*;

use super::*;
use crate::{Area, DiffOf, FileDiff, Way};

/// The change of the file `a`, as somebody would have it on screen.
fn seen(repo: &Repo, area: Area) -> Option<Arc<FileDiff>> {
    let diff = found(repo).diff(&DiffOf::Current, &Control::default());
    let diff = diff.unwrap();
    let mut files = diff.files.iter().enumerate();
    let file = files.find(|(place, file)| diff.area(*place) == area && file.path == path())?;
    Some(Arc::clone(file.1))
}

fn path() -> RepoPath {
    RepoPath::parse("a").unwrap()
}

fn lines(file: &Arc<FileDiff>, way: Way, lines: impl IntoIterator<Item = usize>) -> Action {
    Action::Lines(ChosenLines::new(way, file, lines).unwrap())
}

/// Stages these lines, or takes them back.
fn take(repo: &Repo, way: Way, chosen: impl IntoIterator<Item = usize>) {
    let area = match way {
        Way::Stage => Area::Files,
        Way::Unstage => Area::Staged,
    };
    let file = seen(repo, area).unwrap();
    act(repo, &lines(&file, way, chosen)).unwrap();
}

/// What the next commit has in the file.
fn index(repo: &Repo) -> Option<String> {
    let answer = repo.try_git(&["cat-file", "blob", ":a"]);
    let content = String::from_utf8(answer.stdout).unwrap();
    answer.status.success().then_some(content)
}

fn changed(old: &str, new: &str) -> Repo {
    let repo = Repo::new();
    repo.write("a", old);
    repo.commit("First");
    repo.write("a", new);
    repo
}

const EVERYTHING: std::ops::Range<usize> = 0..1000;

#[test]
fn each_line_goes_to_its_place() {
    // The lines are counted as they stand below each other: first those that go.
    for (old, new, chosen, wanted) in [
        // One of two lines that changed stays where it is.
        (
            "let a = 1;\nlet b = 2;\n",
            "let a = 10;\nlet b = 20;\n",
            &[0, 2][..],
            "let a = 10;\nlet b = 2;\n",
        ),
        (
            "let a = 1;\nlet b = 2;\n",
            "let a = 10;\nlet b = 20;\n",
            &[1, 3],
            "let a = 1;\nlet b = 20;\n",
        ),
        // They have nothing in common, but one goes and one comes.
        ("one\ntwo\n", "x9\ny8\n", &[0, 2], "x9\ntwo\n"),
        ("one\ntwo\n", "x9\ny8\n", &[3], "one\ntwo\ny8\n"),
        ("same\none\n", "same\n", &[0, 1], "same\n"),
        // The line break at the end is missing.
        ("one", "one\ntwo\n", &[2], "one\ntwo\n"),
        ("one\n", "one\ntwo", &[1], "one\ntwo"),
        ("one\ntwo\n", "one\nx9", &[2], "one\ntwo\nx9"),
        ("one\ntwo", "x9\ny8", &[2], "one\ntwo\nx9\n"),
        // Another kind of line breaks.
        ("one\r\ntwo\r\n", "one\nx9\n", &[0, 2], "one\ntwo\r\n"),
    ] {
        let repo = changed(old, new);
        take(&repo, Way::Stage, chosen.iter().copied());
        assert_eq!(index(&repo).unwrap(), wanted, "{old:?} {new:?}");
        take(&repo, Way::Unstage, EVERYTHING);
        assert_eq!(index(&repo).unwrap(), old, "{old:?} {new:?}");
        assert_eq!(std::fs::read(repo.at("a")).unwrap(), new.as_bytes());
    }
}

#[test]
fn files_come_and_go_with_their_lines() {
    let repo = Repo::new();
    repo.script("a", "one\ntwo");
    let whole = std::fs::read_to_string(repo.at("a")).unwrap();
    take(&repo, Way::Stage, [0, 2]);
    assert_eq!(index(&repo).unwrap(), "#!/bin/sh\ntwo\n");
    let mode = |repo: &Repo| git(repo, &["ls-files", "--stage"])[..6].to_owned();
    assert_eq!(mode(&repo), "100755");
    take(&repo, Way::Unstage, [1]);
    assert_eq!(index(&repo).unwrap(), "#!/bin/sh\n");
    take(&repo, Way::Unstage, EVERYTHING);
    assert_eq!(index(&repo), None);
    // Git has a note that it will come, but not what is in it.
    repo.git(&["add", "--intent-to-add", "a"]);
    take(&repo, Way::Stage, [1]);
    assert_eq!(index(&repo).unwrap(), "one\n");
    repo.commit("First");

    repo.git(&["mv", "a", "b"]);
    repo.git(&["reset", "--quiet"]);
    take(&repo, Way::Stage, [1]);
    assert_eq!(index(&repo).unwrap(), "#!/bin/sh\ntwo\n");
    take(&repo, Way::Stage, EVERYTHING);
    assert_eq!(index(&repo), None);
    take(&repo, Way::Unstage, [2]);
    assert_eq!(index(&repo).unwrap(), "two\n");
    assert_eq!(mode(&repo), "100755");
    take(&repo, Way::Unstage, EVERYTHING);
    assert_eq!(index(&repo).unwrap(), whole);
}

#[test]
fn names_and_bytes_of_every_kind_are_kept() {
    let name = "caf\u{e9} \"x\"\\\n\t ";
    let repo = Repo::new();
    repo.write(name, "\u{e9}\n \t\n");
    repo.commit("First");
    repo.write(name, "\u{e8} \t\n \t\n\t \n");
    // Settings that would mend white space, or hide it.
    repo.git(&["config", "apply.whitespace", "fix"]);
    repo.git(&["config", "apply.ignoreWhitespace", "change"]);
    repo.git(&["config", "diff.context", "0"]);
    let diff = found(&repo).diff(&DiffOf::Current, &Control::default());
    let file = &diff.unwrap().files[0];
    act(&repo, &lines(file, Way::Stage, EVERYTHING)).unwrap();
    assert_eq!(
        git(&repo, &["status", "--porcelain", "-z"]),
        format!("M  {name}\0")
    );
}

#[test]
fn nothing_around_a_change_is_needed() {
    let repo = changed("a\na\nb\nc\na\nd\n", "a\na\nd\n");
    repo.git(&["config", "diff.context", "0"]);
    take(&repo, Way::Stage, [1]);
    assert_eq!(index(&repo).unwrap(), "a\na\nb\na\nd\n");
}

#[test]
fn hunks_are_staged_one_after_the_other_from_one_look() {
    let old: Vec<_> = (0..60).map(|line| format!("{}\n", line % 3)).collect();
    let mut new = old.clone();
    new[5] = "five\nand more\n".into();
    new[30] = String::new();
    new[55] = "last\n".into();
    let repo = changed(&old.concat(), &new.concat());
    let file = seen(&repo, Area::Files).unwrap();
    let hunks = [16..30, 0..9, 9..16];
    for hunk in hunks.clone() {
        act(&repo, &lines(&file, Way::Stage, hunk)).unwrap();
    }
    assert_eq!(index(&repo).unwrap(), new.concat());
    // What is staged already is not there a second time.
    let again = act(&repo, &lines(&file, Way::Stage, 0..9));
    assert!(matches!(again, Err(ActionError::Changed)), "{again:?}");
    let file = seen(&repo, Area::Staged).unwrap();
    for hunk in hunks {
        act(&repo, &lines(&file, Way::Unstage, hunk)).unwrap();
    }
    assert_eq!(index(&repo).unwrap(), old.concat());
}

#[test]
fn a_change_that_nobody_has_seen_is_refused() {
    let repo = changed("one\ntwo\n", "x9\ntwo\n");
    let action = lines(&seen(&repo, Area::Files).unwrap(), Way::Stage, EVERYTHING);
    let refused = |repo: &Repo, action: &Action| {
        let before = git(repo, &["ls-files", "--stage"]);
        let result = act(repo, action);
        assert!(matches!(result, Err(ActionError::Changed)), "{result:?}");
        assert_eq!(git(repo, &["ls-files", "--stage"]), before);
    };
    for now in ["x9 \ntwo\n", "zero\nx9\ntwo\n", "x9\ntwo", "one\ntwo\n"] {
        repo.write("a", now);
        refused(&repo, &action);
    }
    repo.write("a", "x9\ntwo\n");
    act(&repo, &action).unwrap();

    let new = Repo::new();
    new.write("a", "one\n");
    let action = lines(&seen(&new, Area::Files).unwrap(), Way::Stage, EVERYTHING);
    new.write("a", "two\n");
    refused(&new, &action);
    new.write("a", "one\n");
    new.git(&["add", "a"]);
    refused(&new, &action);
}

#[test]
fn line_breaks_are_those_that_git_wants() {
    let repo = Repo::new();
    repo.git(&["config", "core.autocrlf", "true"]);
    repo.write("a", "one\r\ntwo\r\n");
    take(&repo, Way::Stage, [1]);
    assert_eq!(index(&repo).unwrap(), "two\n");
    take(&repo, Way::Stage, EVERYTHING);
    assert_eq!(index(&repo).unwrap(), "one\ntwo\n");
    assert_eq!(git(&repo, &["status", "--porcelain"]), "A  a");
}

#[test]
fn only_changed_lines_of_text_can_be_chosen() {
    let repo = changed("one\ntwo\n", "x9\ntwo\n");
    let file = seen(&repo, Area::Files).unwrap();
    assert_eq!(ChosenLines::new(Way::Stage, &file, [2, 7]), None);
    let chosen = ChosenLines::new(Way::Stage, &file, EVERYTHING).unwrap();
    assert_eq!(chosen.count(), 2);
    std::os::unix::fs::symlink("x9", repo.at("link")).unwrap();
    repo.rename("link", "a");
    for area in [Area::Files, Area::Staged] {
        if let Some(file) = seen(&repo, area).filter(|file| file.edit == crate::Edit::Added) {
            assert_eq!(ChosenLines::new(Way::Stage, &file, EVERYTHING), None);
        }
    }
}

#[test]
fn a_last_line_without_its_end_is_not_mixed_up_with_one_above() {
    let repo = changed("b\n", "b\nb");
    repo.git(&["config", "diff.context", "0"]);
    take(&repo, Way::Stage, EVERYTHING);
    take(&repo, Way::Unstage, EVERYTHING);
    assert_eq!(index(&repo).unwrap(), "b\n");
}

fn text() -> impl Strategy<Value = String> {
    let line = prop::sample::select(vec!["a", "b", "ab", "ab c", "", "b\r"]);
    let lines = prop::collection::vec(line, 0..12);
    (lines, any::<bool>()).prop_map(|(lines, ended)| {
        let text = lines.join("\n");
        if ended && !text.is_empty() {
            text + "\n"
        } else {
            text
        }
    })
}

/// Two versions of a file, some of its changed lines, and how many lines git shows around
/// a change.
fn choices() -> impl Strategy<Value = (Repo, String, String, ChosenLines)> {
    let chosen = prop::collection::vec(any::<bool>(), 24);
    let all = (text(), text(), chosen, 0..4_u8);
    all.prop_filter_map("nothing is chosen", |(old, new, chosen, context)| {
        if old == new {
            return None;
        }
        let repo = changed(&old, &new);
        repo.git(&["config", "diff.context", &context.to_string()]);
        let file = seen(&repo, Area::Files)?;
        let some = (0..24).filter(|line| chosen[*line]);
        let some = ChosenLines::new(Way::Stage, &file, some)?;
        Some((repo, old, new, some))
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn whatever_is_staged_in_parts_can_be_taken_back((repo, old, new, some) in choices()) {
        act(&repo, &Action::Lines(some.clone())).unwrap();
        // As many lines as were chosen, and no other ones. A line can get its line break,
        // and then counts as well.
        let staged = seen(&repo, Area::Staged);
        let counts = staged.as_ref().map(|file| file.counts());
        let counted = counts.map_or(0, |counts| counts.added + counts.removed);
        prop_assert!(counted <= some.count() + 2, "{counted} of {some:?}");
        if staged.is_some() {
            take(&repo, Way::Unstage, EVERYTHING);
        }
        prop_assert_eq!(index(&repo).unwrap(), old);
        prop_assert_eq!(std::fs::read(repo.at("a")).unwrap(), new.into_bytes());
    }

    #[test]
    fn whatever_is_staged_in_parts_is_whole_in_the_end((repo, _, new, some) in choices()) {
        act(&repo, &Action::Lines(some)).unwrap();
        if seen(&repo, Area::Files).is_some() {
            take(&repo, Way::Stage, EVERYTHING);
        }
        prop_assert_eq!(index(&repo).unwrap(), new.clone());
        prop_assert_eq!(std::fs::read(repo.at("a")).unwrap(), new.into_bytes());
    }
}
