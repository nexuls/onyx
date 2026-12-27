//! One helper for many files. They go through a socket, and answers come back in memory
//! that both sides share.
//!
//! The app makes that memory. So nothing that the helper sends is ever opened, only read.

use std::fs::File;
use std::io::{self, IoSlice, IoSliceMut, Read as _, Seek as _, Write as _};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd as _, BorrowedFd, OwnedFd};
use std::process::{Child, Stdio};
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{MemfdFlags, memfd_create};
use rustix::io::Errno;
use rustix::net::{
    AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags,
    SendAncillaryBuffer, SendAncillaryMessage, SendFlags, SocketFlags, SocketType, recvmsg,
    sendmsg, socketpair,
};

use super::{AskError, LONGEST, Limits, Patience, Program, Reply, lock, wait};

/// Starting has nothing to do with the file, and may take long on a busy computer.
const START: Duration = Duration::from_secs(20);

/// Stands before each message, since an empty one would look like the end.
const MARK: u8 = 1;

#[derive(Debug)]
pub(super) struct Confined {
    program: Program,
    answer: u64,
    running: Option<Running>,
}

#[derive(Debug)]
struct Running {
    child: Child,
    socket: OwnedFd,
}

impl Drop for Running {
    fn drop(&mut self) {
        // Fails only when it has ended already.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Confined {
    pub(super) fn new(program: Program, answer: u64) -> Self {
        let running = None;
        Self {
            program,
            answer,
            running,
        }
    }

    pub(super) fn rest(&mut self) {
        self.running = None;
    }

    pub(super) fn ask(
        &mut self,
        file: &File,
        request: &[u8],
        patience: Patience<'_>,
    ) -> Result<Reply, AskError> {
        // One that ended while it had nothing to do must not be blamed on this file.
        let running = self.running.take();
        let alive =
            running.and_then(|mut it| matches!(it.child.try_wait(), Ok(None)).then_some(it));
        let running = match alive {
            Some(running) => running,
            None => Running::start(&self.program)?,
        };
        let reply = running.ask(file, request, self.answer, patience)?;
        // After an error it was dropped above, and is gone.
        self.running = Some(running);
        Ok(reply)
    }
}

impl Running {
    fn start(program: &Program) -> Result<Self, AskError> {
        let failed = |error: Errno| AskError::NotStarted(error.into());
        // Keeps messages apart, unlike a stream.
        let kind = SocketType::SEQPACKET;
        let (socket, theirs) =
            socketpair(AddressFamily::UNIX, kind, SocketFlags::CLOEXEC, None).map_err(failed)?;
        let child = {
            // Holds their end of the socket. While it is open we would not notice their end.
            let mut command = program.command();
            command.stdin(Stdio::from(theirs)).stdout(Stdio::null());
            command.spawn().map_err(AskError::NotStarted)?
        };
        let running = Self { child, socket };

        // It says when it is locked in. Without that, the first file would get the blame
        // for a program that does not start.
        let patience = Patience {
            time: START,
            given_up: &|| false,
        };
        let hello = running.receive(patience).map_err(|error| match error {
            AskError::Late => AskError::NotStarted(io::ErrorKind::TimedOut.into()),
            AskError::Died | AskError::GivenUp | AskError::NotStarted(_) => {
                AskError::NotStarted(io::ErrorKind::BrokenPipe.into())
            }
        })?;
        log::debug!("a helper started: {}", String::from_utf8_lossy(&hello));
        Ok(running)
    }

    fn ask(
        &self,
        file: &File,
        request: &[u8],
        most: u64,
        patience: Patience<'_>,
    ) -> Result<Reply, AskError> {
        let shared = memfd_create("onyx-answer", MemfdFlags::CLOEXEC);
        let mut shared = File::from(shared.map_err(|error| AskError::NotStarted(error.into()))?);
        let files = [file.as_fd(), shared.as_fd()];
        send(&self.socket, request, &files).map_err(|_| AskError::Died)?;
        let head = self.receive(patience)?;

        let mut body = Vec::new();
        let read = shared.metadata().and_then(|metadata| {
            // Its own limit prevents this, unless it was taken over.
            if metadata.len() > most {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            body.reserve_exact(usize::try_from(metadata.len()).unwrap_or_default());
            shared.rewind()?;
            (&shared).take(metadata.len()).read_to_end(&mut body)
        });
        read.map_err(|_| AskError::Died)?;
        Ok(Reply { head, body })
    }

    fn receive(&self, patience: Patience<'_>) -> Result<Vec<u8>, AskError> {
        wait(patience, |time| {
            let time = Timespec::try_from(time).map_err(|_| AskError::Late)?;
            let mut ready = [PollFd::new(&self.socket, PollFlags::IN)];
            match poll(&mut ready, Some(&time)) {
                Ok(0) | Err(Errno::INTR) => Ok(None),
                Ok(_) => Ok(Some(())),
                Err(_) => Err(AskError::Died),
            }
        })?;
        let message = receive(&self.socket).ok().flatten();
        Ok(message.ok_or(AskError::Died)?.0)
    }
}

pub(super) fn serve(limits: &Limits, mut answer: impl FnMut(File, &[u8]) -> Reply) {
    let Ok(socket) = io::stdin().as_fd().try_clone_to_owned() else {
        return;
    };
    // Better no preview than one without the lock.
    let Ok(state) = lock::lock(limits) else {
        return;
    };
    // Fails at once when somebody starts this by hand.
    if send(&socket, state.as_bytes(), &[]).is_err() {
        return;
    }
    while let Ok(Some((request, [Some(file), Some(shared)]))) = receive(&socket) {
        let (mut file, mut shared) = (File::from(file), File::from(shared));
        if file.rewind().is_err() {
            return;
        }
        let reply = answer(file, &request);
        if shared.write_all(&reply.body).is_err() || send(&socket, &reply.head, &[]).is_err() {
            return;
        }
    }
}

fn send(socket: &OwnedFd, message: &[u8], files: &[BorrowedFd<'_>]) -> io::Result<()> {
    if message.len() > LONGEST {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut room = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(2))];
    let mut control = SendAncillaryBuffer::new(&mut room);
    if !files.is_empty() && !control.push(SendAncillaryMessage::ScmRights(files)) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let message = [IoSlice::new(&[MARK]), IoSlice::new(message)];
    sendmsg(socket, &message, &mut control, SendFlags::NOSIGNAL)?;
    Ok(())
}

/// A message and its files, or `None` when the other side is gone.
type Message = Option<(Vec<u8>, [Option<OwnedFd>; 2])>;

fn receive(socket: &OwnedFd) -> io::Result<Message> {
    let mut mark = [0];
    let mut message = vec![0; LONGEST];
    let mut room = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(2))];
    let mut control = RecvAncillaryBuffer::new(&mut room);
    let mut parts = [IoSliceMut::new(&mut mark), IoSliceMut::new(&mut message)];
    let came = recvmsg(socket, &mut parts, &mut control, RecvFlags::CMSG_CLOEXEC)?;
    if came.flags.contains(ReturnFlags::TRUNC) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let Some(length) = came.bytes.checked_sub(1) else {
        return Ok(None);
    };
    message.truncate(length);
    let mut files = control.drain().filter_map(|it| match it {
        RecvAncillaryMessage::ScmRights(files) => Some(files),
        RecvAncillaryMessage::ScmCredentials(_) | _ => None,
    });
    let mut files = files.next().into_iter().flatten();
    let files = [files.next(), files.next()];
    Ok(Some((message, files)))
}
