//! [`Growing`]: notices that somebody still writes a file while it is played, such as a
//! download or a recording. Then its end is not the end of the film.

use std::fs::File;

/// Remembers how long a file was.
#[derive(Debug, Default)]
pub struct Growing(Option<(File, u64)>);

impl Growing {
    /// Looks at a file that is about to be read. Blocks for a moment.
    #[must_use]
    pub fn new(file: &File) -> Self {
        let watched = file.try_clone().and_then(|file| {
            let length = file.metadata()?.len();
            Ok((file, length))
        });
        // Without that it only counts as finished.
        Self(watched.ok())
    }

    /// Whether it is longer now. Blocks for a moment.
    pub(crate) fn has_grown(&self) -> bool {
        self.0.as_ref().is_some_and(|(file, before)| {
            let now = file.metadata();
            now.is_ok_and(|now| now.len() > *before)
        })
    }
}
