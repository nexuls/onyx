//! Tests of replacing the last commit.

use super::servers::{publish, with_server};
use super::*;
use crate::CommitId;

fn last(repo: &Repo) -> CommitId {
    CommitId::parse(git(repo, &["rev-parse", "HEAD"])).unwrap()
}

fn amendment(repo: &Repo, text: &str) -> Amendment {
    Amendment::new(last(repo), Message::parse(text).unwrap())
}

#[test]
fn the_last_commit_gets_what_is_staged_and_its_message() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    repo.write("a", "two\n");
    repo.commit("Second");
    repo.write("b", "one\n");
    repo.write("c", "one\n");
    act(&repo, &Action::Stage(paths(&["b"]))).unwrap();
    let old = last(&repo);
    let text = "Seco\u{301}nd\n\n# with b";
    act(&repo, &Action::Amend(amendment(&repo, text))).unwrap();
    let files = &["log", "--format=%B", "--name-only"];
    assert_eq!(git(&repo, files), format!("{text}\n\n\na\nb\nFirst\n\n\na"));
    assert_eq!(git(&repo, &["status", "--porcelain"]), "?? c");

    // Without anything staged only the message changes, and the old commit is not lost.
    let tree = git(&repo, &["rev-parse", "HEAD^{tree}"]);
    act(&repo, &Action::Amend(amendment(&repo, "Third"))).unwrap();
    assert_eq!(git(&repo, &["rev-parse", "HEAD^{tree}"]), tree);
    assert_eq!(git(&repo, &["rev-parse", "HEAD@{2}"]), old.as_str());
}

#[test]
fn only_the_commit_that_was_seen_is_replaced() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    let seen = amendment(&repo, "Other");
    repo.commit("Second");
    let head = last(&repo);
    let result = act(&repo, &Action::Amend(seen.clone()));
    assert!(matches!(result, Err(ActionError::NotLast)), "{result:?}");
    // Agreeing to one thing does not mean another.
    let result = act(&repo, &Action::Amend(seen.clone().although_published()));
    assert!(matches!(result, Err(ActionError::NotLast)), "{result:?}");
    assert_eq!(last(&repo), head);

    let empty = Repo::new();
    let result = act(&empty, &Action::Amend(seen));
    assert!(matches!(result, Err(ActionError::NotLast)), "{result:?}");
}

#[test]
fn a_commit_that_others_may_have_needs_a_yes() {
    let (repo, _server) = with_server();
    publish(&repo);
    let pushed = last(&repo);
    let wanted = amendment(&repo, "Other");
    let result = act(&repo, &Action::Amend(wanted.clone()));
    assert!(matches!(result, Err(ActionError::Published)), "{result:?}");
    assert_eq!(last(&repo), pushed);
    act(&repo, &Action::Amend(wanted.although_published())).unwrap();
    assert_ne!(last(&repo), pushed);
    // The new one is only here.
    act(&repo, &Action::Amend(amendment(&repo, "Once more"))).unwrap();

    // It is the commit that counts, not the branch.
    repo.git(&["reset", "--quiet", "--hard", pushed.as_str()]);
    repo.git(&["switch", "--quiet", "--create", "side"]);
    let result = act(&repo, &Action::Amend(amendment(&repo, "Other")));
    assert!(matches!(result, Err(ActionError::Published)), "{result:?}");
}

#[test]
fn git_does_not_amend_in_the_middle_of_a_merge() {
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    repo.git(&["switch", "--quiet", "--create", "side"]);
    repo.commit("Aside");
    repo.git(&["switch", "--quiet", "main"]);
    repo.commit("Second");
    repo.git(&["merge", "--quiet", "--no-commit", "side"]);
    let result = act(&repo, &Action::Amend(amendment(&repo, "Other")));
    assert_fails(result, "in the middle of a merge");
}

#[test]
fn a_message_is_read_as_it_was_written() {
    let repo = Repo::new();
    let text = "Why\n\n\tindented\n\n\n# not a comment\n\nSigned-off-by: Ada";
    repo.git(&[
        "commit",
        "--quiet",
        "--allow-empty",
        "--cleanup=verbatim",
        "-m",
        text,
    ]);
    let read = |id: &CommitId| found(&repo).message(id, &Control::default());
    assert_eq!(read(&last(&repo)).unwrap(), text);
    let nowhere = CommitId::parse("1".repeat(40)).unwrap();
    assert!(read(&nowhere).is_err());

    // Old repositories have other encodings. In this one, the two bytes are two letters.
    let latin = ["-c", "i18n.commitEncoding=ISO-8859-1", "commit", "--quiet"];
    let message = ["--allow-empty", "-m", "caf\u{e9}"];
    repo.git(&[&latin[..], &message[..]].concat());
    assert_eq!(read(&last(&repo)).unwrap(), "caf\u{c3}\u{a9}");
}
