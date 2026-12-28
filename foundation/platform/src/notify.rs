//! Says something to a user who looks at another app.

/// Why nothing was said.
#[derive(Debug, thiserror::Error)]
pub enum NotifyError {
    /// The desktop shows no notifications.
    #[cfg(target_os = "linux")]
    #[error("the desktop shows no notifications: {0}")]
    Refused(#[from] zbus::Error),
    /// Not done for this system yet.
    #[cfg(not(target_os = "linux"))]
    #[error("notifications are not supported here")]
    Unsupported,
}

/// Lets the desktop show one line. Blocks for a moment.
///
/// # Errors
///
/// Fails when nobody shows it.
pub fn notify(title: &str) -> Result<(), NotifyError> {
    #[cfg(target_os = "linux")]
    {
        zbus::block_on(linux::notify(title)).map_err(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = title;
        Err(NotifyError::Unsupported)
    }
}

/// Whether this system can do it at all.
pub const CAN_NOTIFY: bool = cfg!(target_os = "linux");

#[cfg(target_os = "linux")]
mod linux;
