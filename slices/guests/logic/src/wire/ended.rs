//! [`Ended`]: why the network has no connection to a guest any more. It goes to the log.

/// This guest is gone, or has to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ended {
    /// The speaker has sent them away.
    Closed,
    /// They have left the meeting point, and have no direct connection.
    Left,
    /// Nothing was heard for too long.
    Silent,
    /// The direct connection has broken.
    Broken,
    /// What they send is not from our page, or was changed on the way.
    Nonsense,
    /// They say more than a person can.
    TooMuch,
}
