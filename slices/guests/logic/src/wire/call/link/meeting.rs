//! The way through the meeting point, where every connection begins.

use std::io;
use std::time::Instant;

use tungstenite::{Error, Message};

use super::{Link, SILENCE};
use crate::secret::{Keys, Side};
use crate::wire::call::{Gone, Told};

/// Why the meeting point has ended a connection, from `web/meeting/worker.js`.
const OVER: u16 = 4000;
const SENT_AWAY: u16 = 4001;
const NOBODY: u16 = 4004;
const FULL: u16 = 4029;

impl Link {
    /// What has come through the meeting point.
    pub(super) fn listen(
        &mut self,
        keys: &Keys,
        now: Instant,
        told: &mut Vec<Told>,
    ) -> Result<Instant, Gone> {
        let mut code = None;
        while let Some(socket) = &mut self.socket {
            let is_gone = match socket.read() {
                Ok(Message::Binary(data)) => {
                    self.hear_sealed(data.to_vec(), keys, now, told)?;
                    false
                }
                Ok(Message::Close(frame)) => {
                    code = frame.map(|it| u16::from(it.code));
                    true
                }
                Ok(Message::Text(_) | Message::Ping(_) | Message::Pong(_) | Message::Frame(_)) => {
                    false
                }
                Err(Error::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => {
                    log::info!("the meeting point is gone: {error}");
                    true
                }
            };
            if is_gone {
                self.flush();
                self.socket = None;
                // Only the host sends somebody away, and then the direct way ends as well.
                if code == Some(SENT_AWAY) || !self.is_direct() {
                    return Err(gone(code));
                }
            }
        }
        Ok(now + SILENCE)
    }

    fn hear_sealed(
        &mut self,
        mut data: Vec<u8>,
        keys: &Keys,
        now: Instant,
        told: &mut Vec<Told>,
    ) -> Result<(), Gone> {
        if let Some(greeting) = self.greeting.take() {
            let seal = greeting.agree(Side::Guest, &data, keys);
            self.seal = Some(seal.ok_or(Gone::Broken)?);
            self.heard = now;
            told.push(Told::Connected);
            return Ok(());
        }
        let (_, opener) = self.seal.as_mut().ok_or(Gone::Broken)?;
        let open = opener.open(&mut data).ok_or(Gone::Broken)?.to_vec();
        self.hear(&open, now, told)
    }

    pub(super) fn leave_meeting(&mut self) {
        if let Some(socket) = &mut self.socket
            && socket.can_write()
        {
            // The other side closes it then, and reading tells of that.
            let _ = socket.close(None);
        }
    }
}

const fn gone(code: Option<u16>) -> Gone {
    match code {
        Some(OVER) => Gone::Over,
        Some(NOBODY) => Gone::Nobody,
        Some(FULL) => Gone::Full,
        Some(_) | None => Gone::Broken,
    }
}
