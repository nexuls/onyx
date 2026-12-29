//! [`Udp`]: the sockets for direct connections, and how they look from outside.

use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::net::{SocketAddr, ToSocketAddrs as _, UdpSocket as Socket};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use mio::net::UdpSocket;
use mio::{Interest, Registry, Token, Waker};
use str0m::Candidate;
use str0m::net::Transmit;

use super::stun::{self, Question};
use crate::secret::random;

/// Public servers that tell our address. Two, in case one does not answer.
const SERVERS: [&str; 2] = ["stun.cloudflare.com:3478", "stun.l.google.com:19302"];
/// The way through a router is forgotten after half a minute without packets.
const AGAIN: Duration = Duration::from_secs(20);
/// Nobody waits longer until a server has told our address.
const LOOK: Duration = Duration::from_secs(2);

/// A packet that has arrived.
pub(super) struct Packet<'a> {
    pub(super) from: SocketAddr,
    /// Which of our addresses it was sent to.
    pub(super) to: SocketAddr,
    pub(super) data: &'a [u8],
}

struct Way {
    socket: UdpSocket,
    local: SocketAddr,
    /// As a server has seen it.
    public: Option<SocketAddr>,
}

pub(super) struct Udp {
    ways: Vec<Way>,
    servers: Vec<SocketAddr>,
    /// Looking up names takes time, so another thread does it.
    found: mpsc::Receiver<Vec<SocketAddr>>,
    /// Which way was asked about with it.
    asked: HashMap<Question, usize>,
    again: Instant,
    opened: Instant,
}

impl Udp {
    /// Opens a socket for each address that leads outside. There may be none.
    pub(super) fn open(registry: &Registry, first: usize, waker: Arc<Waker>) -> io::Result<Self> {
        let outside = ["1.1.1.1:53", "[2606:4700:4700::1111]:53"];
        let mut ways = Vec::new();
        for (any, far) in ["0.0.0.0:0", "[::]:0"].into_iter().zip(outside) {
            let Ok((socket, local)) = open(any, far) else {
                continue;
            };
            let mut socket = UdpSocket::from_std(socket);
            registry.register(&mut socket, Token(first + ways.len()), Interest::READABLE)?;
            ways.push(Way {
                socket,
                local,
                public: None,
            });
        }
        let (tell, found) = mpsc::channel();
        thread::Builder::new()
            .name("guests-names".to_owned())
            .spawn(move || {
                let servers = SERVERS.iter().filter_map(|it| it.to_socket_addrs().ok());
                if tell.send(servers.flatten().collect()).is_ok() {
                    // Without it, they are only asked a little later.
                    let _ = waker.wake();
                }
            })?;
        Ok(Self {
            ways,
            servers: Vec::new(),
            found,
            asked: HashMap::new(),
            again: Instant::now(),
            opened: Instant::now(),
        })
    }

    /// Asks for our address again when it is time, and gives when that is next.
    pub(super) fn tick(&mut self, now: Instant) -> Instant {
        if let Ok(servers) = self.found.try_recv() {
            self.servers = servers;
            self.again = now;
        }
        if now >= self.again {
            self.again = now + AGAIN;
            self.asked.clear();
            for (at, way) in self.ways.iter().enumerate() {
                let servers = self.servers.iter();
                for server in servers.filter(|it| it.is_ipv4() == way.local.is_ipv4()) {
                    let question = random();
                    self.asked.insert(question, at);
                    self.send(way.local, *server, &stun::ask(question));
                }
            }
        }
        self.again
    }

    /// The same for a packet of a connection.
    pub(super) fn post(&self, it: &Transmit) {
        self.send(it.source, it.destination, &it.contents);
    }

    /// Sends a packet. Whether it arrives is never certain, so nobody is told.
    pub(super) fn send(&self, from: SocketAddr, to: SocketAddr, data: &[u8]) {
        if let Some(way) = self.ways.iter().find(|it| it.local == from) {
            let _ = way.socket.send_to(data, to);
        }
    }

    /// The next packet for a connection. Answers of the servers are kept here. `None` if there
    /// is nothing more to read.
    pub(super) fn next<'a>(&mut self, buffer: &'a mut [u8]) -> Option<Packet<'a>> {
        for at in 0..self.ways.len() {
            loop {
                let way = &self.ways[at];
                let to = way.local;
                match way.socket.recv_from(buffer) {
                    Ok((size, from)) => {
                        if !self.is_answer(&buffer[..size]) {
                            let data = &buffer[..size];
                            return Some(Packet { from, to, data });
                        }
                    }
                    // Windows says so when somebody we wrote to has no such port.
                    Err(error) if error.kind() == ErrorKind::ConnectionReset => {}
                    Err(_) => break,
                }
            }
        }
        None
    }

    fn is_answer(&mut self, packet: &[u8]) -> bool {
        let question = stun::question(packet);
        let Some(at) = question.and_then(|it| self.asked.remove(&it)) else {
            return false;
        };
        if let Some(address) = stun::address(packet)
            && let Some(way) = self.ways.get_mut(at)
        {
            way.public = Some(address);
        }
        true
    }

    /// When it is known where we can be reached, or no use to wait for more. `None` if that is
    /// already so.
    pub(super) fn knows_at(&self, now: Instant) -> Option<Instant> {
        let is_known = self.ways.iter().all(|it| it.public.is_some());
        let end = self.opened + LOOK;
        (!is_known && now < end).then_some(end)
    }

    /// Where the other side can try to reach us.
    pub(super) fn candidates(&self) -> Vec<Candidate> {
        let ways = self.ways.iter();
        ways.flat_map(|way| {
            let local = Candidate::host(way.local, "udp").ok();
            let public = way.public.filter(|it| *it != way.local);
            let public =
                public.and_then(|it| Candidate::server_reflexive(it, way.local, "udp").ok());
            local.into_iter().chain(public)
        })
        .collect()
    }
}

/// A socket on the address that would be used to reach `far`. Nothing is sent for that.
fn open(any: &str, far: &str) -> io::Result<(Socket, SocketAddr)> {
    let probe = Socket::bind(any)?;
    probe.connect(far)?;
    let socket = Socket::bind((probe.local_addr()?.ip(), 0))?;
    socket.set_nonblocking(true)?;
    let local = socket.local_addr()?;
    Ok((socket, local))
}
