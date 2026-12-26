//! [`Origin`]: what a history is made from.

use onyx_core::AbsPath;
use onyx_git::{Head, References};

use crate::repository_model::RepositoryModel;

/// If one of these is another one, then so is the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Origin {
    root: AbsPath,
    head: Head,
    references: References,
}

impl Origin {
    /// As it is now. `None` until the repository was read.
    pub(crate) fn of(model: &RepositoryModel) -> Option<Self> {
        let state = model.state()?;
        Some(Self {
            root: model.repository().root().clone(),
            head: state.status.head.clone(),
            references: state.references.clone(),
        })
    }
}
