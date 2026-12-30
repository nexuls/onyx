//! A repository with a trap at every place where git is known to run a program that
//! the repository names. Reading must not spring any of them, and changing only once the user
//! knows of them.
//!
//! Each trap has to spring for an ordinary git first. Otherwise a mistake in a trap
//! would look like safety: git runs a content filter only if a file has a new time
//! but its old size, for example.
//!
//! When a new way becomes known, add it here before closing it.
#![cfg(unix)]
#![allow(clippy::unwrap_used, reason = "helpers of tests fail loudly")]

use std::collections::BTreeSet;

use onyx_core::NonEmpty;
use onyx_git::{
    Action, ActionError, Amendment, BranchName, ChosenLines, CommitId, DiffOf, Files, Git, Head,
    HistoryOf, Message, Programs, Read, RepoPath, Repository, SwitchTo, Way,
};
use onyx_jobs::Control;
use onyx_testkit::Repo;

mod merging;
mod traps;

use traps::{Hostile, around};

#[test]
fn reading_a_hostile_repository_runs_nothing_of_it() {
    let hostile = Hostile::new();
    let merge = hostile.merge.as_str();
    let mut sprung = BTreeSet::new();
    let ordinary: [&[&str]; 6] = [
        &["status"],
        &["diff"],
        &["diff", "--no-ext-diff"],
        &["log", "--patch"],
        &["log", "--patch", "--diff-merges=on"],
        &["show", merge],
    ];
    for command in ordinary {
        hostile.touch();
        // Some of the traps make git fail, but only after they have sprung.
        let _ = hostile.repo.try_git(command);
        sprung.extend(hostile.sprung());
    }
    let all = [
        "clean",
        "diff-command",
        "external-diff",
        "hooks/post-index-change",
        "included",
        "merge-driver",
        "module",
        "monitor",
        "process",
        "signature",
        "smudge",
        "textconv",
    ];
    assert_eq!(
        sprung,
        all.map(ToOwned::to_owned).into(),
        "a trap is broken"
    );

    let base = hostile.repo.git(&["rev-parse", &format!("{merge}^")]);
    let base = CommitId::parse(base.trim_ascii()).unwrap();
    let control = Control::default();
    let path = |path: &str| RepoPath::parse(path).unwrap();
    let Head::Branch { name: main, .. } = around(&hostile).status(&control).unwrap().head else {
        panic!("no branch");
    };
    let questions = [
        Read::Status,
        Read::KnownFiles,
        Read::NewFolders,
        Read::NewFiles,
        Read::FilesIn(hostile.merge.clone()),
        Read::References,
        Read::Branches,
        Read::Stashes,
        Read::Unstaged,
        Read::Staged,
        Read::History(HistoryOf::AllBranches),
        Read::History(HistoryOf::CurrentBranch),
        Read::History(HistoryOf::Folder(path("module"))),
        Read::History(HistoryOf::File(path("a.txt"))),
        Read::Commit(hostile.merge.clone()),
        Read::CommitCount(hostile.merge.clone()),
        Read::Numbers(hostile.merge.clone()),
        Read::LineCounts(hostile.merge.clone()),
        Read::Details(hostile.merge.clone()),
        Read::PushTarget(main.clone()),
        Read::Servers,
        Read::AddressOf("origin".into()),
        Read::Entries,
        Read::Tip,
        Read::OnlyIn(main.clone()),
        Read::Adrift,
        Read::Message(hostile.merge.clone()),
        Read::ServersWith(hostile.merge.clone()),
        Read::StagedTree,
        Read::Files(Files::OfStash {
            base,
            stash: hostile.merge.clone(),
        }),
        Read::Files(Files::Missing),
    ];
    for question in questions {
        hostile.touch();
        let repository = around(&hostile);
        let answer = repository.read(&question, &control).unwrap();
        assert!(repository.status(&control).unwrap().changes.len() > 1);
        // Nothing is only in one place here.
        let is_empty = matches!(
            question,
            Read::OnlyIn(_) | Read::Adrift | Read::Stashes | Read::Files(Files::Missing)
        );
        assert_eq!(answer.is_empty(), is_empty, "{question:?}");
        assert_eq!(hostile.sprung(), BTreeSet::new(), "{question:?}");
    }
}

#[test]
fn nothing_runs_before_the_user_has_agreed() {
    let hostile = Hostile::new();
    let paths = ["a.txt", "a.md", "c.bin", "module"].map(|path| RepoPath::parse(path).unwrap());
    let paths = NonEmpty::from_items(paths).unwrap();
    hostile.touch();
    let diff = around(&hostile).diff(&DiffOf::Current, &Control::default());
    let lines = diff.unwrap().files.into_iter().find_map(|file| {
        let is_wanted = file.path.as_path().ends_with("a.md");
        let chosen = ChosenLines::new(Way::Stage, &file, 0..9);
        chosen.filter(|_| is_wanted)
    });
    let last = hostile.repo.git(&["rev-parse", "HEAD"]);
    let last = CommitId::parse(last.trim_ascii()).unwrap();
    let amendment = Amendment::new(last, Message::parse("x").unwrap());
    // Only in the index, as if somebody had deleted the file.
    let blob = hostile.repo.git(&["rev-parse", "HEAD:a.txt"]);
    let entry = format!(
        "100644,{},gone.txt",
        String::from_utf8_lossy(blob.trim_ascii())
    );
    let add = ["update-index", "--add", "--cacheinfo", &entry];
    hostile.repo.git(&add);
    let gone = RepoPath::parse("gone.txt").unwrap();
    let side = BranchName::parse("side").unwrap();
    let actions = [
        (Action::Lines(lines.unwrap()), "process"),
        (Action::Stage(paths.clone()), "clean"),
        (Action::Unstage(paths), "hooks/post-index-change"),
        (Action::Restore(NonEmpty::one(gone)), "smudge"),
        // Before there is another commit, and as if the user had agreed to that.
        (
            Action::Amend(amendment.although_published()),
            "hooks/pre-commit",
        ),
        (
            Action::Commit(Message::parse("x").unwrap()),
            "hooks/pre-commit",
        ),
        (Action::Fetch, "get"),
        (Action::Pull, "get"),
        (Action::Push, "send"),
        (Action::Switch(SwitchTo::Branch(side)), "clean"),
    ];
    let control = Control::default();
    for (action, trap) in actions {
        hostile.touch();
        let repository = around(&hostile);
        let act = |accepted| repository.act(&action, &accepted, |_| {}, &control);
        let Err(ActionError::Unknown(programs)) = act(Programs::default()) else {
            panic!("{action:?} did not ask");
        };
        assert_eq!(hostile.sprung(), BTreeSet::new(), "{action:?}");
        // Some of the traps make git fail.
        let _ = act(programs);
        let sprung = hostile.sprung();
        assert!(sprung.contains(trap), "{action:?} ran {sprung:?}");
        // Nobody was asked about the programs of a repository inside this one.
        assert!(!sprung.contains("module"), "{action:?}");
    }
}

#[test]
fn putting_changes_aside_stops_before_a_submodule_with_programs() {
    let hostile = Hostile::new();
    hostile.touch();
    // The trap is there: git alone runs it.
    let _ = hostile.repo.try_git(&["stash", "--include-untracked"]);
    assert!(hostile.sprung().contains("module"));

    let hostile = Hostile::new();
    hostile.touch();
    let control = Control::default();
    let repository = around(&hostile);
    let accepted = repository.programs(&control).unwrap();
    let result = repository.act(&Action::Stash(None), &accepted, |_| {}, &control);
    let Err(ActionError::InnerPrograms(path)) = result else {
        panic!("{result:?}");
    };
    assert_eq!(path.as_path(), "module");
    assert_eq!(hostile.sprung(), BTreeSet::new());
}

#[test]
fn missing_objects_are_not_fetched() {
    let origin = Repo::new();
    origin.write("a.txt", "one\n");
    origin.commit("First");
    origin.write("a.txt", "two\n");
    origin.commit("Second");
    origin.git(&["config", "uploadpack.allowFilter", "true"]);
    let url = format!("file://{}", origin.path().as_path().display());

    let repo = Repo::new();
    let sprung = repo.at("sprung");
    repo.script(
        "fetch",
        &format!(
            "echo fetch >> '{}'\nexec git-upload-pack \"$@\"",
            sprung.display()
        ),
    );
    for name in ["first", "second"] {
        repo.git(&[
            "clone",
            "--quiet",
            "--no-checkout",
            "--filter=blob:none",
            &url,
            name,
        ]);
        let program = repo.at("fetch");
        let program = program.to_str().unwrap();
        repo.git(&["-C", name, "config", "remote.origin.uploadpack", program]);
    }
    let id = origin.git(&["rev-parse", "HEAD"]);
    let id = CommitId::parse(id.trim_ascii()).unwrap();

    // The trap works.
    repo.git(&["-C", "first", "show", id.as_str()]);
    assert!(sprung.exists());
    std::fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&sprung)
        .unwrap();

    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let control = Control::default();
    let folder = onyx_core::AbsPath::parse(repo.at("second")).unwrap();
    let second = Repository::around(&folder, &git, &control)
        .unwrap()
        .unwrap();
    assert!(second.read(&Read::Commit(id), &control).is_err());
    assert_eq!(std::fs::read(&sprung).unwrap(), b"");
}

#[test]
fn filters_of_the_user_still_work() {
    let repo = Repo::new();
    repo.write(".gitattributes", "*.txt filter=upper\n");
    repo.write("a.txt", "ONE\n");
    repo.commit("First");
    let settings = std::fs::read_to_string(repo.settings().as_path()).unwrap();
    let settings = settings + "[filter \"upper\"]\n\tclean = tr a-z A-Z\n";
    repo.write("../settings", &settings);
    // The repository tries to replace the program of the user.
    repo.git(&["config", "filter.upper.clean", "echo replaced"]);
    repo.write("a.txt", "one\n");

    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let control = Control::default();
    let repository = Repository::around(&repo.path(), &git, &control)
        .unwrap()
        .unwrap();
    let diff = repository.read(&Read::Unstaged, &control).unwrap();
    assert_eq!(String::from_utf8(diff).unwrap(), "");
}
