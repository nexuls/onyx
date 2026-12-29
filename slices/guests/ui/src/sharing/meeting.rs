//! Whether guests can come, and why not.

use onyx_guests::NotMet;

/// Whether guests can come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meeting {
    /// The meeting point is being called.
    Calling,
    /// They can.
    Open,
    /// Not now. It is tried again. Those who are connected directly stay.
    Away(NotMet),
}

/// Why nothing can be shared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// There is no address in the settings.
    NoMeetingPoint,
    /// The system gives us no thread or no sockets.
    NoNetwork,
}
