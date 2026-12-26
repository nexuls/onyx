//! Understands that a server wants something that only the user can answer.
//!
//! Git and SSH ask in a terminal, or in a window if the user has a program for that. An action
//! has neither terminal nor input, so without such a program it fails.

use super::ActionError;
use crate::GitError;

/// What a server or SSH wants from the user. Each has the line that says so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unanswered {
    /// To know who the user is: a password, or a key.
    Login(String),
    /// Whether this is the right server, as SSH does not know it.
    Server(String),
}

/// SSH warns that a server is another one than before.
const OTHER_SERVER: &str = "IDENTIFICATION HAS CHANGED";

/// Tells a question that nobody could answer from other failures. SSH does not translate its
/// lines. Git translates only that a login was wrong, which is shown as it is then.
pub(super) fn explain(error: ActionError) -> ActionError {
    let ActionError::Git(GitError::Failed { words }) = &error else {
        return error;
    };
    // The user has to read that in full, and no answer would help.
    if words.contains(OTHER_SERVER) {
        return error;
    }
    let mut lines = words.lines().map(str::trim);
    lines
        .find_map(question)
        .map_or(error, ActionError::Unanswered)
}

fn question(line: &str) -> Option<Unanswered> {
    let is_login = line.contains(": Permission denied (")
        || line.starts_with("fatal: could not read Username for ")
        || line.starts_with("fatal: could not read Password for ")
        || line.starts_with("fatal: Authentication failed for ");
    let line = || line.trim_start_matches("fatal: ").to_owned();
    if is_login {
        Some(Unanswered::Login(line()))
    } else if line() == "Host key verification failed." {
        Some(Unanswered::Server(line()))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn explained(words: &str) -> Option<Unanswered> {
        let words = format!("{words}\nfatal: Could not read from remote repository.");
        let error = explain(GitError::Failed { words }.into());
        if let ActionError::Unanswered(question) = error {
            Some(question)
        } else {
            None
        }
    }

    #[test]
    fn a_question_that_nobody_could_answer_is_told_from_a_failure() {
        let login = |line: &str| Some(Unanswered::Login(line.to_owned()));
        // What git and SSH really said, on trial servers.
        let denied = "me@localhost: Permission denied (publickey).";
        let without_window = format!("ssh_askpass: exec(/usr/lib/ssh/ssh-askpass): No\r\n{denied}");
        assert_eq!(explained(&without_window), login(denied));
        let name = "could not read Username for 'https://localhost': terminal prompts disabled";
        assert_eq!(explained(&format!("fatal: {name}")), login(name));
        let wrong = "Authentication failed for 'https://localhost/a.git/'";
        assert_eq!(explained(&format!("fatal: {wrong}")), login(wrong));
        let unknown = "Host key verification failed.";
        assert_eq!(
            explained(unknown),
            Some(Unanswered::Server(unknown.to_owned()))
        );

        let changed = "@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @";
        assert_eq!(explained(&format!("{changed}\n{unknown}")), None);
        assert_eq!(explained("error: open(\"a\"): Permission denied"), None);
        assert_eq!(explained("fatal: repository 'https://a/' not found"), None);
    }
}
