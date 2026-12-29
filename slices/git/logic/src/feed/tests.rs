//! Tests of the [`Feed`] against real repositories, changed as in a terminal.

use std::path::Path;
use std::sync::mpsc::Receiver;
#[cfg(unix)]
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use onyx_fs::{PathsWatch, Reach};
use onyx_testkit::Repo;

use super::*;
use crate::{BranchName, Change, ChangeKind, CommitId, Git, Head, Read};

/// Every system must be served, so both ways are tried on each.
const WAYS: [Way; 2] = [Way::Single, Way::Tree];

/// Long enough for a computer that is busy with other tests.
const PATIENCE: Duration = Duration::from_secs(20);

struct Followed {
    feed: Feed,
    news: Receiver<Snapshot>,
}

impl Followed {
    fn new(way: Way, repo: &Repo, folder: &str) -> Self {
        let git = Git::find().unwrap().with_users_settings(repo.settings());
        let folder = onyx_core::AbsPath::parse(repo.at(folder)).unwrap();
        let found = Repository::around(&folder, &git, &Control::default());
        let (sender, news) = channel();
        let feed = Feed::open_in(way, found.unwrap().unwrap(), move |snapshot| {
            // The test may have ended.
            let _ = sender.send(snapshot);
        });
        Self { feed, news }
    }

    /// Waits for a snapshot that is as wanted, whatever comes before.
    #[track_caller]
    fn wait(&self, what: &str, wanted: impl Fn(&Snapshot) -> bool) {
        let mut last = None;
        loop {
            let Ok(news) = self.news.recv_timeout(PATIENCE) else {
                panic!("never seen: {what}, but at last {last:#?}");
            };
            if wanted(&news) {
                return;
            }
            last = Some(news);
        }
    }

    #[track_caller]
    fn wait_for_state(&self, what: &str, wanted: impl Fn(&State) -> bool) {
        self.wait(what, |news| {
            news.state.as_ref().is_ok_and(|state| wanted(state))
        });
    }

    /// Waits until exactly these files are changed.
    #[track_caller]
    fn wait_for_changes(&self, wanted: &[&str]) {
        self.wait_for_state(&format!("{wanted:?}"), |state| {
            let changes = state.status.changes.iter();
            let paths = changes.map(|change| change.path.as_path());
            paths.eq(wanted.iter().map(Path::new))
        });
    }
}

fn branch(state: &State) -> Option<&BranchName> {
    match &state.status.head {
        Head::Branch { name, .. } => Some(name),
        Head::Detached(_) => None,
    }
}

#[test]
fn changes_made_elsewhere_arrive() {
    for way in WAYS {
        let repo = Repo::new();
        repo.write("a", "one\n");
        repo.write("deep/er/b", "one\n");
        repo.commit("First");
        let followed = Followed::new(way, &repo, "");
        followed.wait_for_changes(&[]);
        repo.write("deep/er/b", "other\n");
        followed.wait_for_changes(&["deep/er/b"]);
        repo.git(&["add", "deep"]);
        followed.wait_for_state("a staged change", |state| {
            matches!(
                state.status.changes[..],
                [Change {
                    kind: ChangeKind::Staged(_),
                    ..
                }]
            )
        });
        repo.git(&["commit", "--quiet", "-m", "Second"]);
        followed.wait_for_changes(&[]);
        repo.git(&["switch", "--quiet", "--create", "side/way"]);
        followed.wait_for_state("another branch", |state| {
            branch(state) == BranchName::parse("side/way").ok().as_ref()
        });
        // Changes nothing but a file deep in the data of git.
        repo.git(&["update-ref", "refs/remotes/origin/x", "HEAD~1"]);
        repo.git(&[
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ]);
        repo.git(&["config", "remote.origin.url", "."]);
        repo.git(&["branch", "--quiet", "--set-upstream-to=origin/x"]);
        let ahead = |state: &State| match &state.status.head {
            Head::Branch { upstream, .. } => upstream.as_ref()?.distance.map(|by| by.ahead),
            Head::Detached(_) => None,
        };
        followed.wait_for_state("one commit ahead", |state| ahead(state) == Some(1));
        repo.git(&["update-ref", "refs/remotes/origin/x", "HEAD"]);
        followed.wait_for_state("all pushed", |state| ahead(state) == Some(0));
        repo.git(&["bisect", "start"]);
        followed.wait_for_state("a search", |state| {
            state.unfinished == Some(Unfinished::Bisect)
        });
    }
}

/// The state stays the same, but what is made of it does not.
#[test]
fn every_change_is_told_and_so_is_a_branch_that_moves() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    repo.commit("Second");
    repo.write("a", "two\n");
    let followed = Followed::new(Way::of_system(), &repo, "");
    let next = || followed.news.recv_timeout(PATIENCE).unwrap();
    let mut before = next();
    repo.write("a", "six\n");
    let mut after = next();
    // One change can be told in several parts.
    while let Ok(news) = followed.news.recv_timeout(Duration::from_millis(300)) {
        (before, after) = (after, news);
    }
    let state = |news: &Snapshot| Arc::clone(news.state.as_ref().unwrap());
    assert!(Arc::ptr_eq(&state(&before), &state(&after)));
    assert!(before.reading < after.reading);
    // The last ones that were seen.
    let seen = std::cell::RefCell::new(state(&after).references.clone());
    let moved = |state: &State| seen.replace(state.references.clone()) != state.references;
    repo.git(&["branch", "side", "HEAD~1"]);
    followed.wait_for_state("a new branch", moved);
    repo.git(&["branch", "--force", "side", "HEAD"]);
    followed.wait_for_state("a branch elsewhere", moved);
}

#[test]
fn folders_that_come_later_are_followed() {
    for way in WAYS {
        let repo = Repo::new();
        repo.write(".gitignore", "ignored\n");
        repo.commit("First");
        let followed = Followed::new(way, &repo, "");
        followed.wait_for_changes(&[]);
        // Git does not mention empty folders, so nothing is published for them.
        std::process::Command::new("mkdir")
            .arg("-p")
            .arg(repo.at("new/er"))
            .status()
            .unwrap();
        repo.write("marker", "");
        followed.wait_for_changes(&["marker"]);
        repo.write("new/er/a", "");
        followed.wait_for_changes(&["marker", "new/er/a"]);
        repo.git(&["add", "--all"]);
        repo.git(&["commit", "--quiet", "-m", "Second"]);
        followed.wait_for_changes(&[]);
        // The folder goes, and comes back as another one.
        repo.git(&["checkout", "--quiet", "HEAD~1"]);
        followed.wait_for_state("no branch", |state| branch(state).is_none());
        repo.git(&["checkout", "--quiet", "main"]);
        followed.wait_for_state("the branch", |state| branch(state).is_some());
        repo.write("new/er/a", "other");
        followed.wait_for_changes(&["new/er/a"]);
        // What was ignored may count from now on.
        repo.write("ignored/b", "");
        repo.write(".gitignore", "\n");
        followed.wait_for_changes(&[".gitignore", "new/er/a", "ignored/b"]);
        repo.write("ignored/.gitignore", "*\n");
        followed.wait_for_changes(&[".gitignore", "new/er/a"]);
    }
}

/// Windows lets nobody rename a folder while something in it is watched.
#[cfg(not(windows))]
#[test]
fn a_repository_that_goes_and_returns_is_noticed() {
    for way in WAYS {
        let repo = Repo::new();
        repo.git(&["init", "--quiet", "inner"]);
        let followed = Followed::new(way, &repo, "inner");
        followed.wait_for_changes(&[]);
        repo.rename("inner/.git", "gone");
        followed.wait("a failure", |news| news.state.is_err());
        repo.rename("gone", "inner/.git");
        followed.wait_for_changes(&[]);
        repo.rename("inner", "gone");
        followed.wait("a failure", |news| news.state.is_err());
        repo.git(&["init", "--quiet", "inner"]);
        followed.wait_for_changes(&[]);
        repo.write("inner/a", "");
        followed.wait_for_changes(&["a"]);
    }
}

#[test]
fn a_git_that_runs_beside_is_not_disturbed() {
    let repo = Repo::new();
    let followed = Followed::new(Way::of_system(), &repo, "");
    for number in 0..30 {
        repo.write("a", &number.to_string());
        // Fails if anybody else holds a lock.
        repo.commit("Next");
        followed.feed.refresh();
    }
    let last = CommitId::parse(repo.git(&["rev-parse", "HEAD"]).trim_ascii()).unwrap();
    followed.wait_for_state(
        "the last commit",
        |state| matches!(&state.status.head, Head::Branch { tip: Some(tip), .. } if *tip == last),
    );
}

/// Otherwise every reading would be the reason for the next one.
#[test]
fn reading_is_not_a_change() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    repo.write("a", "two\n");
    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let control = Control::default();
    let repository = Repository::around(&repo.path(), &git, &control).unwrap();
    let repository = repository.unwrap();
    let (sender, changes) = channel();
    let mut watch = PathsWatch::start(move |change| _ = sender.send(change)).unwrap();
    watch.add(repository.root(), Reach::Below).unwrap();
    // macOS also reports what happened shortly before.
    if cfg!(target_vendor = "apple") {
        while changes.recv_timeout(Duration::from_millis(500)).is_ok() {}
    }
    for question in [
        Read::Status,
        Read::KnownFiles,
        Read::NewFolders,
        Read::References,
    ] {
        repository.read(&question, &control).unwrap();
    }
    repository.unfinished(&control).unwrap();
    repo.write("last", "");
    let first = changes.recv_timeout(PATIENCE).unwrap();
    let last = repository.root().as_path().join("last");
    assert_eq!(first, onyx_fs::Change::Entry(last));
}

#[cfg(unix)]
#[test]
fn closing_ends_a_git_that_hangs() {
    let repo = Repo::new();
    repo.script("slow", "echo $$ > \"$0.started\"\nexec sleep 600");
    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let repository = Repository::around(&repo.path(), &git, &Control::default());
    let slow = repository
        .unwrap()
        .unwrap()
        .with_git(Git::at(repo.at("slow")));
    let (sender, news) = channel();
    let feed = Feed::open(slow, move |snapshot| _ = sender.send(snapshot));
    while !repo.at("slow.started").exists() {
        thread::yield_now();
    }
    drop(feed);
    // The thread has let go of its end, and has said nothing.
    let end = news.recv_timeout(PATIENCE);
    assert!(matches!(end, Err(RecvTimeoutError::Disconnected)));
}
