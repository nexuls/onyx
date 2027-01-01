//! A connection with the bus of the desktop that lives on a thread of its own, for
//! services that Onyx offers there.
//!
//! The thread both waits for the end and answers what comes in meanwhile. So nothing that
//! is called from the bus may block it.

use std::convert::Infallible;
use std::io;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use async_channel::Sender;
use zbus::Connection;

/// Dropping it takes the service and its name from the bus, and waits for that. Calls that
/// wait for something of Onyx have to be let go before.
#[derive(Debug)]
pub(crate) struct Served {
    /// Nothing is ever sent. Its end is the sign.
    end: Option<Sender<Infallible>>,
    thread: Option<JoinHandle<()>>,
}

impl Served {
    /// Runs `begin` on the new thread, and waits for its answer. The connection that comes
    /// with that stays open.
    pub(crate) fn start<T: Send + 'static>(
        name: &str,
        begin: impl AsyncFnOnce() -> (T, Option<Connection>) + Send + 'static,
    ) -> io::Result<(T, Self)> {
        let (end, ended) = async_channel::bounded(1);
        let (tell, told) = mpsc::channel();
        let run = async move || {
            let (answer, connection) = begin().await;
            // Nobody is there any more if the other thread has ended.
            let _ = tell.send(answer);
            if let Some(connection) = connection {
                let _ = ended.recv().await;
                // Whoever has just called still gets an answer.
                connection.graceful_shutdown().await;
            }
        };
        let thread = thread::Builder::new()
            .name(name.into())
            .spawn(move || zbus::block_on(run()))?;
        let answer = told.recv().map_err(io::Error::other)?;
        let served = Self {
            end: Some(end),
            thread: Some(thread),
        };
        Ok((answer, served))
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        self.end = None;
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::warn!("a service of the desktop broke down");
        }
    }
}
