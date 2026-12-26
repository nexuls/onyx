//! Tests with real repositories.

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use onyx_testkit::Repo;

use super::*;
use crate::{BranchName, Git};

fn find(repo: &Repo) -> Repository {
    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let found = Repository::around(&repo.path(), &git, &Control::default());
    found.unwrap().unwrap()
}

fn start(repository: Repository, of: HistoryOf) -> (History, Receiver<Part>) {
    let (sender, parts) = channel();
    let history = History::start(repository, of, move |part| {
        // The test may have seen enough.
        let _ = sender.send(part);
    });
    (history, parts)
}

/// Everything there is, put together as an interface would.
fn blocks(repository: Repository, of: HistoryOf) -> Vec<Arc<Block>> {
    let (_history, parts) = start(repository, of);
    let mut blocks = Vec::new();
    loop {
        match parts.recv_timeout(Duration::from_secs(20)).unwrap() {
            Part::Block(place, block) => {
                blocks.truncate(place);
                assert_eq!(blocks.len(), place);
                blocks.push(block);
            }
            Part::End(result) => {
                result.unwrap();
                return blocks;
            }
        }
    }
}

fn subjects(repo: &Repo, of: HistoryOf) -> Vec<String> {
    let blocks = blocks(find(repo), of);
    let commits = blocks.iter().flat_map(|block| &block.commits);
    commits.map(|commit| commit.subject.to_string()).collect()
}

/// `main` with two commits, and `other` with one more that is not in `main`.
fn two_branches() -> Repo {
    let repo = Repo::new();
    repo.write("folder/old.txt", "one\ntwo\nthree\n");
    repo.commit("First");
    repo.git(&["switch", "--quiet", "-c", "other"]);
    repo.write("other.txt", "");
    repo.commit("Other");
    repo.git(&["switch", "--quiet", "main"]);
    repo.git(&["mv", "folder/old.txt", "new.txt"]);
    repo.commit("Second");
    repo
}

#[test]
fn a_history_has_the_commits_that_were_asked_for() {
    let repo = two_branches();
    repo.write("new.txt", "changed\n");
    // Has commits of its own, which are no history.
    repo.git(&["stash", "--quiet"]);
    let path = |path: &str| crate::RepoPath::parse(path).unwrap();
    let mut all = subjects(&repo, HistoryOf::AllBranches);
    all.sort();
    assert_eq!(all, ["First", "Other", "Second"]);
    let current = subjects(&repo, HistoryOf::CurrentBranch);
    assert_eq!(current, ["Second", "First"]);
    let folder = subjects(&repo, HistoryOf::Folder(path("folder")));
    assert_eq!(folder, ["Second", "First"]);
    // Also from the time when it had another name.
    repo.git(&["config", "log.follow", "false"]);
    let file = subjects(&repo, HistoryOf::File(path("new.txt")));
    assert_eq!(file, ["Second", "First"]);
    let commits = &blocks(find(&repo), HistoryOf::File(path("new.txt")))[0].commits;
    let names: Vec<_> = commits.iter().map(|commit| commit.path.clone()).collect();
    assert_eq!(names, [Some(path("new.txt")), Some(path("folder/old.txt"))]);
    let never = subjects(&repo, HistoryOf::File(path("[n]ew.txt")));
    assert_eq!(never, [""; 0]);
}

#[test]
fn a_commit_is_read_with_its_names() {
    let repo = two_branches();
    repo.git(&["tag", "-a", "v1", "-m", "Tag"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    repo.git(&["config", "log.excludeDecoration", "refs/tags/*"]);
    let name = |name: &str| BranchName::parse(name).unwrap();
    let head = |repo: &Repo| {
        let blocks = blocks(find(repo), HistoryOf::CurrentBranch);
        blocks[0].commits.clone()
    };
    let commits = head(&repo);
    assert_eq!(commits[0].parents, [commits[1].id.clone()]);
    assert_eq!(commits[1].parents, []);
    assert_eq!(&*commits[0].author, "Ada");
    let since_1970 = commits[0]
        .time
        .duration_since(std::time::SystemTime::UNIX_EPOCH);
    assert_eq!(since_1970.unwrap().as_secs(), 1_767_323_045);
    assert_eq!(
        commits[0].references,
        [
            Reference::Current(name("main")),
            Reference::Tag(name("v1")),
            Reference::Remote(name("origin/main")),
        ]
    );
    repo.git(&["switch", "--quiet", "--detach", "other"]);
    let detached = [Reference::Detached, Reference::Branch(name("other"))];
    assert_eq!(head(&repo)[0].references, detached);
}

#[test]
fn an_empty_repository_has_an_empty_history() {
    let repo = Repo::new();
    let path = crate::RepoPath::parse("a").unwrap();
    for of in [
        HistoryOf::AllBranches,
        HistoryOf::CurrentBranch,
        HistoryOf::File(path),
    ] {
        assert_eq!(blocks(find(&repo), of), []);
    }
}

#[test]
fn commits_come_in_blocks_of_one_size() {
    let repo = Repo::new();
    repo.many_commits(BLOCK * 2 + 3);
    let sizes: Vec<_> = blocks(find(&repo), HistoryOf::CurrentBranch)
        .iter()
        .map(|block| block.commits.len())
        .collect();
    assert_eq!(sizes, [BLOCK, BLOCK, 3]);
}

#[cfg(unix)]
#[test]
fn what_is_there_is_shown_while_git_still_looks() {
    let repo = two_branches();
    // It never ends by itself.
    let script = "git \"$@\"\ncase \"$*\" in *' log '*) exec sleep 600;; esac";
    repo.script("slow", script);
    let slow = find(&repo).with_git(Git::at(repo.at("slow")));
    let (history, parts) = start(slow, HistoryOf::CurrentBranch);
    let next = || parts.recv_timeout(Duration::from_secs(20)).unwrap();
    // They may come one after the other.
    while !matches!(next(), Part::Block(0, block) if block.commits.len() == 2) {}
    drop(history);
    let last = next();
    assert!(
        matches!(last, Part::End(Err(GitError::Cancelled))),
        "{last:?}"
    );
}

#[test]
fn the_graph_goes_on_from_block_to_block() {
    let repo = Repo::new();
    repo.many_commits(BLOCK + 10);
    repo.git(&["branch", "old", "main~5"]);
    repo.git(&["switch", "--quiet", "old"]);
    repo.commit("Newer");
    let read = blocks(find(&repo), HistoryOf::AllBranches);
    let rows: Vec<_> = read
        .iter()
        .flat_map(|block| block.graph().unwrap())
        .collect();
    assert_eq!(rows.len(), BLOCK + 11);
    let ends = rows.iter().filter(|row| row.from_above.is_empty()).count();
    assert_eq!(ends, 2);
    assert_eq!(rows.iter().filter(|row| row.parents.is_empty()).count(), 1);
    assert_eq!((read[0].width, read[1].width), (2, 1));

    let folder = crate::RepoPath::parse("folder").unwrap();
    repo.write("folder/a.txt", "");
    repo.commit("In a folder");
    let read = blocks(find(&repo), HistoryOf::Folder(folder));
    assert_eq!(read[0].graph(), None);
}

#[cfg(unix)]
#[test]
fn commits_that_come_one_by_one_are_shown_soon() {
    let repo = Repo::new();
    repo.commit("Again");
    // It is never quiet for long.
    let script = "case \"$*\" in *' log '*) while git \"$@\"; do sleep 0.002; done;; esac
        exec git \"$@\"";
    repo.script("steady", script);
    let steady = find(&repo).with_git(Git::at(repo.at("steady")));
    let (_history, parts) = start(steady, HistoryOf::CurrentBranch);
    let grown = std::iter::from_fn(|| parts.recv_timeout(Duration::from_secs(20)).ok())
        .find(|part| matches!(part, Part::Block(_, block) if block.commits.len() > 2));
    assert!(matches!(grown, Some(Part::Block(0, block)) if block.commits.len() < BLOCK));
}
