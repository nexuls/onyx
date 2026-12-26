//! [`Question`]: what the user decides before git goes on.

use onyx_git::{Action, Publication};

/// Something that would come next, but only if the user wants it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// To send a branch to a server that does not have it. Others may see it there.
    Publish(Publication),
    /// To get the commits because of which the server has refused a push.
    Fetch,
}

impl Question {
    /// The user wants it. Hand the answer to [`super::Repositories::go_on`].
    #[must_use]
    pub fn agreed(self) -> Action {
        match self {
            Self::Publish(publication) => Action::Publish(publication),
            Self::Fetch => Action::Fetch,
        }
    }
}
