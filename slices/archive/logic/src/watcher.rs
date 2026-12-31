//! [`Watcher`]: whoever wants an archive unpacked, and what can go wrong with that.

use std::ops::ControlFlow;

use onyx_core::{AbsPath, ByteSize};
use onyx_fs::ChangeError;

use crate::{Password, ReadError};

/// Whoever wants an archive unpacked. Its answers may take as long as it likes.
pub trait Watcher {
    /// Asked before each step. May wait.
    fn go_on(&self) -> ControlFlow<()>;
    /// So many more bytes of the archive were read, and this is being written.
    fn read(&mut self, bytes: u64, at: &AbsPath);
    /// Something was left out or is not whole. The words name it.
    fn problem(&mut self, words: String);
    /// It becomes this large, which is suspicious for such a small archive. Whether to go on.
    fn accepts(&mut self, size: ByteSize) -> bool;
    /// The archive is locked. `again` says that the last password was wrong. Without an
    /// answer the work ends.
    fn password(&mut self, again: bool) -> Option<Password>;
}

/// Why nothing can be used of what was unpacked.
#[derive(Debug, thiserror::Error)]
pub enum UnpackError {
    /// The archive gives nothing.
    #[error(transparent)]
    Read(#[from] ReadError),
    /// Nothing can be written.
    #[error(transparent)]
    Write(#[from] ChangeError),
    /// So that the system keeps some room.
    #[error("it would leave less than {0} free on the drive")]
    NoRoom(ByteSize),
    /// The user does not want that much.
    #[error("it would become much larger than usual")]
    TooMuch,
}
