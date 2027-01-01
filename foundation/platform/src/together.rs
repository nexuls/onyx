//! One running Onyx: a second start hands over what it was started for, and ends.
//!
//! Desktops start a program once for each folder that they want to show. Without this,
//! each would get a window and a memory of its own.
//!
//! Only Linux can do it so far. Elsewhere every start is the first.

use async_channel::{Receiver, Sender};
use onyx_core::Destination;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::paths;

/// What Onyx was started for, or asked for while it runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrival {
    /// What to show. With nothing, only the window shall come to the front.
    pub places: Vec<Destination>,
    /// Proves to the desktop that the user has asked for it. Without one it may keep the
    /// window where it is.
    pub token: Option<String>,
}

/// What a start has found.
#[derive(Debug)]
pub enum Meeting {
    /// No other Onyx runs. From now on, others find this one.
    First(Reception),
    /// Another Onyx shows it, so there is nothing left to do.
    PassedOn,
    /// Nobody can be asked, or the other one does not answer. This one is on its own.
    Alone,
}

/// Where later starts arrive. Once it is dropped, the next start is the first again.
#[derive(Debug)]
pub struct Reception {
    arrivals: Receiver<Heard>,
    #[cfg(target_os = "linux")]
    _served: crate::served::Served,
}

impl Reception {
    /// Everything that arrives, one after the other. It ends with the reception.
    #[must_use]
    pub fn arrivals(&self) -> Receiver<Heard> {
        self.arrivals.clone()
    }
}

impl Drop for Reception {
    fn drop(&mut self) {
        // Whoever still waits tries again elsewhere.
        self.arrivals.close();
        while self.arrivals.try_recv().is_ok() {}
    }
}

/// Something that has arrived. Its sender waits until it is taken, and tries again elsewhere
/// if it is dropped before, because this Onyx is about to end.
#[derive(Debug)]
pub struct Heard {
    arrival: Arrival,
    answer: Sender<()>,
}

impl Heard {
    /// Takes it. It has to be shown then.
    #[must_use]
    pub fn take(self) -> Arrival {
        // Whoever asked may have lost patience.
        let _ = self.answer.try_send(());
        self.arrival
    }
}

/// Looks for an Onyx that runs, and hands over what there is to show. Blocks.
#[must_use]
pub fn meet(arrival: &Arrival) -> Meeting {
    #[cfg(target_os = "linux")]
    return linux::meet(arrival.clone(), zbus::connection::Builder::session);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = arrival;
        Meeting::Alone
    }
}
