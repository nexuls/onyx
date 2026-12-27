//! Keeps the screen on while somebody watches it without touching anything.
//!
//! GPUI can only keep the computer from sleeping, and leaves the screen to go dark or to be
//! locked, at least on Linux.

/// The screen stays on for as long as this lives.
#[derive(Debug)]
pub struct Awake {
    #[cfg(target_os = "linux")]
    _hold: linux::Hold,
}

/// Why the screen may go dark.
#[derive(Debug, thiserror::Error)]
pub enum AwakeError {
    /// The desktop has nothing that could be asked, or it said no.
    #[cfg(target_os = "linux")]
    #[error("the desktop does not keep the screen on: {0}")]
    Refused(#[from] zbus::Error),
    /// Not done for this system yet.
    #[cfg(not(target_os = "linux"))]
    #[error("keeping the screen on is not supported here")]
    Unsupported,
}

/// Keeps the screen on. The desktop may show `reason` to the user. Blocks for a moment.
///
/// # Errors
///
/// Fails when nobody can be asked for it.
pub fn keep_awake(reason: &str) -> Result<Awake, AwakeError> {
    #[cfg(target_os = "linux")]
    {
        let hold = zbus::block_on(linux::hold(reason))?;
        Ok(Awake { _hold: hold })
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = reason;
        Err(AwakeError::Unsupported)
    }
}

#[cfg(target_os = "linux")]
mod linux;
