//! Tests of getting commits from servers and sending them there. The servers are folders.

use super::*;

/// A repository with a server that has its first commit.
pub(super) fn with_server() -> (Repo, Repo) {
    let server = Repo::new();
    server.git(&["init", "--quiet", "--bare", "--initial-branch=main", "bare"]);
    let repo = Repo::new();
    repo.write("a", "one\n");
    repo.commit("First");
    let place = server.at("bare");
    repo.git(&["remote", "add", "origin", place.to_str().unwrap()]);
    (repo, server)
}

/// Pushes a branch that is new on the server, as if the user had agreed to the place.
pub(super) fn publish(repo: &Repo) {
    let result = act(repo, &Action::Push);
    let Err(ActionError::Unpublished(publication)) = result else {
        panic!("{result:?}");
    };
    act(repo, &Action::Publish(publication)).unwrap();
}

#[test]
fn commits_travel_to_a_server_and_back() {
    let (repo, server) = with_server();
    let result = act(&repo, &Action::Push);
    let Err(ActionError::Unpublished(publication)) = result else {
        panic!("{result:?}");
    };
    // Nothing was sent, and the user can see where it would go.
    assert_eq!(git(&server, &["-C", "bare", "for-each-ref"]), "");
    assert_eq!(publication.branch().to_string(), "main");
    assert_eq!(publication.server(), "origin");
    assert_eq!(publication.address(), server.at("bare").to_str().unwrap());
    act(&repo, &Action::Publish(publication)).unwrap();
    assert_eq!(
        git(&repo, &["rev-parse", "@{upstream}"]),
        git(&repo, &["rev-parse", "main"])
    );

    // Somebody else goes on.
    let other = Repo::new();
    let place = server.at("bare");
    other.git(&["pull", "--quiet", place.to_str().unwrap(), "main"]);
    other.write("a", "two\n");
    other.commit("Second");
    other.git(&["push", "--quiet", place.to_str().unwrap(), "main"]);
    act(&repo, &Action::Fetch).unwrap();
    assert_eq!(
        git(&repo, &["rev-list", "--count", "main..origin/main"]),
        "1"
    );
    assert_eq!(std::fs::read(repo.at("a")).unwrap(), b"one\n");
    // A file in the way stays as it is.
    repo.write("a", "mine\n");
    assert_fails(act(&repo, &Action::Pull), "a");
    assert_eq!(std::fs::read(repo.at("a")).unwrap(), b"mine\n");
    repo.write("a", "one\n");
    // The user may like to rebase, but not from here.
    repo.git(&["config", "pull.rebase", "true"]);
    act(&repo, &Action::Pull).unwrap();
    assert_eq!(std::fs::read(repo.at("a")).unwrap(), b"two\n");

    // Both sides have something new: nothing moves, and nothing is forced.
    other.write("b", "theirs\n");
    other.commit("Third");
    other.git(&["push", "--quiet", place.to_str().unwrap(), "main"]);
    repo.write("c", "ours\n");
    repo.commit("Ours");
    let (ours, theirs) = (
        git(&repo, &["rev-parse", "main"]),
        git(&other, &["rev-parse", "main"]),
    );
    repo.git(&["config", "remote.origin.push", "+refs/heads/main"]);
    let result = act(&repo, &Action::Push);
    assert!(matches!(result, Err(ActionError::FetchFirst)), "{result:?}");
    act(&repo, &Action::Fetch).unwrap();
    let result = act(&repo, &Action::Push);
    assert!(matches!(result, Err(ActionError::PullFirst)), "{result:?}");
    let result = act(&repo, &Action::Pull);
    assert!(
        matches!(result, Err(ActionError::Diverged { .. })),
        "{result:?}"
    );
    assert_eq!(git(&repo, &["rev-parse", "main"]), ours);
    assert_eq!(git(&server, &["-C", "bare", "rev-parse", "main"]), theirs);
}

#[test]
fn a_push_goes_only_where_the_user_expects_it() {
    let (repo, server) = with_server();
    let branches = || {
        git(
            &server,
            &["-C", "bare", "for-each-ref", "--format=%(refname:short)"],
        )
    };
    publish(&repo);
    repo.git(&["switch", "--quiet", "--create", "feat/x", "origin/main"]);
    repo.commit("Not for everybody");
    let result = act(&repo, &Action::Push);
    assert!(
        matches!(&result, Err(ActionError::OtherName { upstream, .. }) if upstream == "origin/main"),
        "{result:?}"
    );
    repo.git(&["branch", "--unset-upstream"]);
    publish(&repo);
    assert_eq!(branches(), "feat/x\nmain");

    // A copy of the user's own, beside the server that the branch follows.
    server.git(&["init", "--quiet", "--bare", "fork"]);
    let fork = server.at("fork");
    repo.git(&["remote", "add", "fork", fork.to_str().unwrap()]);
    repo.git(&["config", "remote.pushDefault", "fork"]);
    repo.git(&[
        "switch",
        "--quiet",
        "--create",
        "feat/y",
        "--track",
        "origin/main",
    ]);
    act(&repo, &Action::Push).unwrap();
    assert_eq!(branches(), "feat/x\nmain");
    let there = git(
        &server,
        &["-C", "fork", "for-each-ref", "--format=%(refname:short)"],
    );
    assert_eq!(there, "feat/y");

    repo.git(&["switch", "--quiet", "--detach"]);
    assert!(matches!(
        act(&repo, &Action::Push),
        Err(ActionError::NoBranch)
    ));
    let alone = Repo::new();
    alone.commit("First");
    assert!(matches!(
        act(&alone, &Action::Push),
        Err(ActionError::NoServer)
    ));
}

#[test]
fn a_question_of_ssh_is_told_as_one() {
    let (repo, _server) = with_server();
    repo.git(&["remote", "set-url", "origin", "ssh://localhost/none"]);
    let line = "ada@localhost: Permission denied (publickey).";
    // From the settings of the user, so nobody has to accept it.
    let ssh = format!("echo '{line}' >&2; exit 255 #");
    let settings = repo.settings();
    let file = settings.as_path().to_str().unwrap();
    repo.git(&["config", "--file", file, "core.sshCommand", &ssh]);
    match act(&repo, &Action::Fetch) {
        Err(ActionError::Unanswered(Unanswered::Login(said))) => assert_eq!(said, line),
        other => panic!("{other:?}"),
    }
}
