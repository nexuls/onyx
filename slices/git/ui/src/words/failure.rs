//! What the user reads when something was not done, and why.

use onyx_git::{Action, ActionError, GitError, SwitchTo, Way};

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
        Action::Fetch => "Could not fetch",
        Action::Pull => "Could not pull",
        Action::Push => "Could not push",
    }
}

/// Why something was not done.
pub(crate) fn reason(error: &ActionError) -> String {
    match error {
        ActionError::Git(GitError::Failed { words }) if !words.is_empty() => words.clone(),
        // It begins with a name, whose letters stay as they are.
        ActionError::NotPlaced { .. } | ActionError::InnerPrograms(_) => format!("{error}."),
        ActionError::Unknown(_)
        | ActionError::Changed
        | ActionError::NotLast
        | ActionError::Published
        | ActionError::BranchMoved
        | ActionError::OnlyThere(_)
        | ActionError::Adrift(_)
        | ActionError::NoStash
        | ActionError::Conflicts(_)
        | ActionError::NoBranch
        | ActionError::NoServer
        | ActionError::OtherName { .. }
        | ActionError::Git(_) => {
            let words = error.to_string();
            let mut letters = words.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            format!("{}{}.", first.collect::<String>(), letters.as_str())
        }
    }
}
