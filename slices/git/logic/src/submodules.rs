//! Repositories inside a repository. They have settings and hooks of their own, and nobody
//! was asked about those.

use onyx_jobs::Control;

use crate::os_bytes::records;
use crate::{GitError, Read, RepoPath, Repository};

impl Repository {
    /// A submodule that brings programs, or that has another one which does. For what makes
    /// git work inside of them. Blocks.
    pub(crate) fn submodule_with_programs(
        &self,
        control: &Control,
    ) -> Result<Option<RepoPath>, GitError> {
        let entries = self.read(&Read::Entries, control)?;
        for path in records(&entries).filter_map(submodule) {
            let path = RepoPath::parse(path).map_err(|_| GitError::Misunderstood)?;
            let inner = self.inside(&path);
            // Git does not look into one that is not checked out.
            let git = inner.root().as_path().join(".git");
            if git.symlink_metadata().is_err() {
                continue;
            }
            if !inner.programs(control)?.is_empty()
                || inner.submodule_with_programs(control)?.is_some()
            {
                return Ok(Some(path));
            }
        }
        Ok(None)
    }
}

/// The path, if this entry is a submodule: `160000 <id> <stage> TAB <path>`.
pub(crate) fn submodule(entry: &[u8]) -> Option<&[u8]> {
    let entry = entry.strip_prefix(b"160000 ")?;
    let tab = entry.iter().position(|byte| *byte == b'\t')?;
    Some(&entry[tab + 1..])
}
