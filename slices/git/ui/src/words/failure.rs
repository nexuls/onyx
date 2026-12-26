//! What the user reads when something was not done, and why.

use onyx_git::{Action, ActionError, GitError, RepoPath, SwitchTo, Way};

/// The title of a message that something failed.
pub(crate) const fn not_done(action: &Action) -> &'static str {
    match action {
        Action::Lines(lines) => match lines.way() {
            Way::Stage => "Could not stage the lines",
            Way::Unstage => "Could not take the lines back",
        },
        Action::Stage(_) => "Could not stage",
        Action::Unstage(_) => "Could not take back",
        Action::Restore(_) => "Could not put the files back",
        Action::Commit(_) => "Could not commit",
        Action::Amend(_) => "Could not amend the last commit",
        Action::Switch(SwitchTo::New(_)) => "Could not make the branch",
        Action::Switch(_) => "Could not switch",
        Action::RenameBranch { .. } => "Could not rename the branch",
        Action::DeleteBranch(_) => "Could not delete the branch",
        Action::Stash(_) => "Could not put the changes aside",
        Action::ApplyStash(_) => "Could not put all changes back",
        Action::DropStash(_) => "Could not drop the stash",
        Action::Merge => "The merge is not finished",
        Action::ConcludeMerge => "Could not commit the merge",
        Action::AbortMerge(_) => "Could not abort the merge",
        Action::Fetch => "Could not fetch",
        Action::Pull => "Could not pull",
        Action::Push => "Could not push",
        Action::Publish(_) => "Could not publish the branch",
    }
}

/// Why something was not done.
pub(crate) fn reason(error: &ActionError) -> String {
    match error {
        ActionError::Git(GitError::Failed { words }) if !words.is_empty() => words.clone(),
        // It begins with a name, whose letters stay as they are.
        ActionError::NotPlaced { .. }
        | ActionError::InnerPrograms(_)
        | ActionError::Diverged { .. } => format!("{error}."),
        ActionError::AlreadyThere { files, conflicts } => already_there(files, conflicts),
        ActionError::Unknown(_)
        | ActionError::Changed
        | ActionError::NotLast
        | ActionError::Published
        | ActionError::BranchMoved
        | ActionError::OnlyThere(_)
        | ActionError::Adrift(_)
        | ActionError::NoStash
        | ActionError::NoCommit
        | ActionError::Conflicts(_)
        | ActionError::InTheWay(_)
        | ActionError::NoUpstream
        | ActionError::NoMerge
        | ActionError::NoBranch
        | ActionError::NoServer
        | ActionError::Unpublished(_)
        | ActionError::FetchFirst
        | ActionError::PullFirst
        | ActionError::Unanswered(_)
        | ActionError::OtherName { .. }
        | ActionError::Git(_) => {
            let words = error.to_string();
            let mut letters = words.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            format!("{}{}.", first.collect::<String>(), letters.as_str())
        }
    }
}

/// What happened in a sentence, and the names below it.
fn already_there(files: &[RepoPath], conflicts: &[RepoPath]) -> String {
    let mut words = match files.len() {
        1 => "1 new file is already there, so it was left alone.".to_owned(),
        count => format!("{count} new files are already there, so they were left alone."),
    };
    words.push_str(" Everything else is back.");
    if !conflicts.is_empty() {
        words.push(' ');
        words.push_str(&reason(&ActionError::Conflicts(conflicts.to_vec())));
    }
    for file in files {
        words.push('\n');
        words.push_str(&file.as_path().display().to_string());
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_files_that_are_there_are_told_in_a_sentence() {
        let path = |name: &str| RepoPath::parse(name).unwrap();
        let said = |files: &[&str], conflicts: &[&str]| {
            let all = |names: &[&str]| names.iter().map(|name| path(name)).collect();
            reason(&ActionError::AlreadyThere {
                files: all(files),
                conflicts: all(conflicts),
            })
        };
        assert_eq!(
            said(&["in/a"], &[]),
            "1 new file is already there, so it was left alone. Everything else is back.\nin/a"
        );
        assert_eq!(
            said(&["a", "b"], &["c"]),
            "2 new files are already there, so they were left alone. Everything else is back. \
             The same lines were changed in c, which has both versions now.\na\nb"
        );
    }
}
