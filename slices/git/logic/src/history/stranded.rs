//! Finds commits that only one name leads to. Without it, nobody would find them again.

use onyx_jobs::Control;

use super::Commit;
use super::records::Records;
use crate::{BranchName, GitError, Read, Repository};

impl Repository {
    /// The commits that are in this branch and nowhere else, neither here nor on a server,
    /// as far as is known here. The newest first. Blocks.
    pub(crate) fn only_in(
        &self,
        branch: &BranchName,
        control: &Control,
    ) -> Result<Vec<Commit>, GitError> {
        self.commits(&Read::OnlyIn(branch.clone()), control)
    }

    /// The commits that are checked out and in no branch. Blocks.
    pub(crate) fn adrift(&self, control: &Control) -> Result<Vec<Commit>, GitError> {
        self.commits(&Read::Adrift, control)
    }

    fn commits(&self, read: &Read, control: &Control) -> Result<Vec<Commit>, GitError> {
        let mut commits = Vec::new();
        let mut records = Records::default();
        records.push(&self.read(read, control)?, |commit| commits.push(commit))?;
        records.finish(|_| {})?;
        Ok(commits)
    }
}
