//! [`Progress`]: how far a job is.

use onyx_core::AbsPath;

/// So many files, links and folders, and so many bytes in them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Amount {
    /// Files, links and folders.
    pub items: u64,
    /// The length of all files.
    pub bytes: u64,
}

/// How far a job is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    /// What is finished.
    pub done: Amount,
    /// What there is to do. Still growing while the job looks around.
    pub total: Amount,
    /// Whether the total is known.
    pub counted: bool,
    /// What it works on.
    pub current: AbsPath,
}

impl Progress {
    /// The finished part, from 0 to 1. `None` while nobody can know.
    #[must_use]
    pub fn part(&self) -> Option<f32> {
        // Files may grow while they are copied, so the end is not passed.
        #[allow(clippy::cast_precision_loss, reason = "enough for a bar")]
        let part = |done: u64, total: u64| (done as f32 / total as f32).min(1.0);
        match (self.counted, self.total) {
            (true, Amount { bytes: 1.., .. }) => Some(part(self.done.bytes, self.total.bytes)),
            (true, Amount { items: 1.., .. }) => Some(part(self.done.items, self.total.items)),
            _ => None,
        }
    }
}
