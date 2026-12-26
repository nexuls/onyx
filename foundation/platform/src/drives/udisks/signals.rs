//! [`Signals`]: wakes whoever waits for the drives to change.
//!
//! `UDisks2` tells it over D-Bus, and mounts are reported by the kernel through a file.
//! To wait for both at once, a thread turns the first into a file as well.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::Duration;

use futures_lite::StreamExt as _;
use rustix::event::{EventfdFlags, eventfd};
use zbus::{Connection, MatchRule, MessageStream};

use super::SERVICE;

/// One drive that is plugged in causes many signals. The answer to all is the same.
const PAUSE: Duration = Duration::from_millis(150);

/// Can be read from as soon as a drive has changed.
#[derive(Debug)]
pub(crate) struct Signals(Arc<OwnedFd>);

impl Signals {
    /// Starts to listen. If the service cannot be reached there is never a signal.
    pub(crate) fn listen() -> io::Result<Self> {
        let flag = eventfd(0, EventfdFlags::NONBLOCK | EventfdFlags::CLOEXEC)?;
        let flag = Arc::new(flag);
        let listener = Arc::downgrade(&flag);
        thread::Builder::new()
            .name("drive signals".into())
            .spawn(move || {
                if let Err(error) = zbus::block_on(pass_on(&listener)) {
                    log::debug!("drives that are not mounted appear late: {error}");
                }
            })?;
        Ok(Self(flag))
    }

    /// Waits until the drive is done with changing, and forgets the signals so far.
    pub(crate) fn settle(&self) {
        thread::sleep(PAUSE);
        // Fails only when there was none.
        let _ = rustix::io::read(&*self.0, &mut [0; 8]);
    }
}

impl AsFd for Signals {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

/// Ends with the first signal after nobody waits any more.
async fn pass_on(listener: &Weak<OwnedFd>) -> zbus::Result<()> {
    let bus = Connection::system().await?;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(SERVICE)
        .build()?;
    let mut signals = MessageStream::for_match_rule(rule, &bus, None).await?;
    while let Some(signal) = signals.next().await {
        signal?;
        let Some(flag) = listener.upgrade() else {
            return Ok(());
        };
        // Fails only when it is full of signals that nobody has seen, which is enough.
        let _ = rustix::io::write(&*flag, &1_u64.to_ne_bytes());
    }
    Ok(())
}
