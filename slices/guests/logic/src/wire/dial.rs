//! Calls the meeting point, which may take long. The rest happens in `meeting` for a host, and in
//! `call` for a guest.

use std::io::{self, Read, Write};
use std::net::{TcpStream as Tcp, ToSocketAddrs as _};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use mio::Waker;
use mio::net::TcpStream;
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use tungstenite::handshake::HandshakeError;
use tungstenite::http::{HeaderValue, StatusCode};
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, WebSocket, client::IntoClientRequest as _};

use super::{Address, NotMet};
use crate::secret::Keys;

/// For everything together.
const LONGEST: Duration = Duration::from_secs(15);
/// For one of the addresses that the meeting point has.
const ONE: Duration = Duration::from_secs(5);
/// Between two looks at a call that is not through yet.
const PAUSE: Duration = Duration::from_millis(5);
/// In bytes. The meeting point passes on nothing that is longer than 64 KB.
const LONGEST_MESSAGE: usize = 80 * 1024;
/// What waits for a line that takes nothing. For the whole talk, so more than for one guest.
const MOST_WAITING: usize = 64 * 1024 * 1024;
/// In which the host shows that it is the one who has begun the talk.
const PROOF: &str = "onyx-proof";

pub(super) type Socket = WebSocket<Stream>;

/// Who calls.
#[derive(Clone, Debug)]
pub(super) enum Caller {
    /// With what shows that it is the same as before.
    Host {
        proof: String,
    },
    Guest,
}

impl Caller {
    pub(super) const fn path(&self) -> &'static str {
        match self {
            Self::Host { .. } => "host",
            Self::Guest => "guest",
        }
    }
}

/// TCP, with encryption unless it stays on this computer.
pub(super) enum Stream {
    Plain(TcpStream),
    Sealed(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Stream {
    pub(super) const fn tcp_mut(&mut self) -> &mut TcpStream {
        match self {
            Self::Plain(tcp) => tcp,
            Self::Sealed(it) => &mut it.sock,
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(it) => it.read(buffer),
            Self::Sealed(it) => it.read(buffer),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(it) => it.write(data),
            Self::Sealed(it) => it.write(data),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(it) => it.flush(),
            Self::Sealed(it) => it.flush(),
        }
    }
}

/// Calls on a thread of its own, which wakes ours when it is done.
pub(super) fn call(
    address: Address,
    keys: Keys,
    caller: Caller,
    waker: Arc<Waker>,
) -> mpsc::Receiver<Result<Socket, NotMet>> {
    let (tell, call) = mpsc::channel();
    let thread = thread::Builder::new().name("guests-call".to_owned());
    let thread = thread.spawn(move || {
        // Nobody listens if it was ended meanwhile.
        if tell.send(dial(&address, &keys, &caller)).is_ok() {
            let _ = waker.wake();
        }
    });
    if let Err(error) = thread {
        // The channel is closed then, and it is tried again.
        log::error!("the meeting point cannot be called: {error}");
    }
    call
}

/// Connects, and gives a socket that never waits.
fn dial(address: &Address, keys: &Keys, caller: &Caller) -> Result<Socket, NotMet> {
    let end = Instant::now() + LONGEST;
    let tcp = connect(address).map_err(|error| {
        log::info!("the meeting point does not answer: {error}");
        NotMet::Silent
    })?;
    let stream = if address.is_secure() {
        seal(tcp, address.endpoint().0)?
    } else {
        Stream::Plain(tcp)
    };
    let request = address.socket(keys, caller).into_client_request();
    let mut request = request.map_err(|_| NotMet::Strange)?;
    if let Caller::Host { proof } = caller {
        let proof = HeaderValue::from_str(proof).map_err(|_| NotMet::Strange)?;
        request.headers_mut().insert(PROOF, proof);
    }
    let config = WebSocketConfig::default()
        .max_message_size(Some(LONGEST_MESSAGE))
        .max_frame_size(Some(LONGEST_MESSAGE))
        .max_write_buffer_size(MOST_WAITING);
    let mut call = tungstenite::client::client_with_config(request, stream, Some(config));
    loop {
        match call {
            Ok((socket, _)) => return Ok(socket),
            Err(HandshakeError::Failure(error)) => return Err(not_met(&error)),
            Err(HandshakeError::Interrupted(_)) if Instant::now() > end => {
                return Err(NotMet::Silent);
            }
            Err(HandshakeError::Interrupted(half)) => {
                thread::sleep(PAUSE);
                call = half.handshake();
            }
        }
    }
}

fn connect(address: &Address) -> io::Result<TcpStream> {
    let mut last = io::ErrorKind::NotFound.into();
    for one in address.endpoint().to_socket_addrs()? {
        match Tcp::connect_timeout(&one, ONE) {
            Ok(tcp) => {
                // A "Next" is small, and must not wait for more to come.
                tcp.set_nodelay(true)?;
                tcp.set_nonblocking(true)?;
                return Ok(TcpStream::from_std(tcp));
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// Trusts whom the system trusts.
fn seal(tcp: TcpStream, host: &str) -> Result<Stream, NotMet> {
    let mut roots = RootCertStore::empty();
    let system = rustls_native_certs::load_native_certs();
    roots.add_parsable_certificates(system.certs);
    if roots.is_empty() {
        log::error!("no certificates of the system: {:?}", system.errors);
    }
    // Chosen here, since rustls stops the program if it finds two kinds and has to choose.
    let provider = Arc::new(aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| NotMet::Strange)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_owned()).map_err(|_| NotMet::Strange)?;
    let client = ClientConnection::new(Arc::new(config), name).map_err(|_| NotMet::Strange)?;
    Ok(Stream::Sealed(Box::new(StreamOwned::new(client, tcp))))
}

fn not_met(error: &Error) -> NotMet {
    log::info!("the meeting point does not let us in: {error}");
    let Error::Http(answer) = error else {
        return NotMet::Strange;
    };
    match answer.status() {
        StatusCode::TOO_MANY_REQUESTS => NotMet::Busy,
        status if status.is_server_error() => NotMet::Busy,
        _ => NotMet::Strange,
    }
}

/// Whether something is kept, and sent when there is room.
pub(super) fn is_later(error: &Error) -> bool {
    matches!(error, Error::Io(it) if it.kind() == io::ErrorKind::WouldBlock)
}
