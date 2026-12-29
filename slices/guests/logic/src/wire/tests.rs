//! The whole network of a host against a meeting point that the test plays itself. So it is
//! also the guest, whose messages only pass there.

use std::net::{TcpListener, TcpStream};
use std::sync::OnceLock;
use std::time::Duration;

use onyx_talk::{Frame, GuestName, VERSION, View};
use tungstenite::handshake::server::{Request, Response};
use tungstenite::{Message, WebSocket};

use super::*;
use crate::host::{Host, Order};
use crate::new_pass;
use crate::secret::{Greeting, Keys, Opener, Sealer, Side};

mod hostile;

const GUEST: u32 = 7;

struct Stage {
    wire: Wire,
    heard: async_channel::Receiver<Heard>,
    listener: TcpListener,
    keys: Keys,
}

/// A connection of the host, with its address and its proof.
struct Call {
    /// Under which number the guest is known now.
    guest: u32,
    socket: WebSocket<TcpStream>,
    path: String,
    proof: String,
}

struct Guest {
    sealer: Sealer,
    opener: Opener,
}

/// Making them is slow on purpose, so all tests share a code.
fn keys() -> (Code, Keys) {
    static KEYS: OnceLock<(Code, Keys)> = OnceLock::new();
    let make = || {
        let code = Code::parse("7K4M-Q2XP-9TRD").unwrap();
        (code.clone(), Keys::of(&code))
    };
    KEYS.get_or_init(make).clone()
}

fn stage() -> Stage {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (code, keys) = keys();
    // Without a direct way, so that no test asks a server on the internet.
    let address = Address::parse(&address).unwrap();
    let (wire, heard) = Wire::start(address, code, Direct::Never).unwrap();
    Stage {
        wire,
        heard,
        listener,
        keys,
    }
}

impl Stage {
    fn accept(&self) -> Call {
        let (tcp, _) = self.listener.accept().unwrap();
        tcp.set_nodelay(true).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let (mut path, mut proof) = (String::new(), String::new());
        let look = |request: &Request, answer: Response| {
            path = request.uri().to_string();
            proof = request.headers()["onyx-proof"].to_str().unwrap().to_owned();
            Ok(answer)
        };
        let socket = tungstenite::accept_hdr(tcp, look).unwrap();
        assert_eq!(self.next(), Heard::Met);
        Call {
            guest: GUEST,
            socket,
            path,
            proof,
        }
    }

    fn next(&self) -> Heard {
        self.heard.recv_blocking().unwrap()
    }
}

impl Call {
    fn send(&mut self, guest: u32, data: &[u8]) {
        let message = [&guest.to_be_bytes(), data].concat();
        self.socket.send(Message::binary(message)).unwrap();
    }

    fn read(&mut self) -> (u32, Vec<u8>) {
        loop {
            if let Message::Binary(data) = self.socket.read().unwrap() {
                let (guest, rest) = data.split_first_chunk().unwrap();
                return (u32::from_be_bytes(*guest), rest.to_vec());
            }
        }
    }

    fn greet(&mut self, keys: &Keys) -> Guest {
        let greeting = Greeting::new();
        self.send(self.guest, greeting.public());
        let theirs = loop {
            // Others may be asked for their numbers meanwhile.
            let (to, theirs) = self.read();
            if to == self.guest {
                break theirs;
            }
        };
        let (sealer, opener) = greeting.agree(Side::Guest, &theirs, keys).unwrap();
        Guest { sealer, opener }
    }

    fn say(&mut self, guest: &mut Guest, frame: &Frame<'_>) {
        self.send(self.guest, &guest.sealer.seal(&frame.write()));
    }

    fn hear(&mut self, guest: &mut Guest) -> Vec<u8> {
        let (to, mut data) = self.read();
        assert_eq!(to, self.guest);
        guest.opener.open(&mut data).unwrap().to_vec()
    }
}

fn join() -> FromGuest {
    let name = GuestName::parse("Asha").unwrap();
    let version = VERSION;
    FromGuest::Join { version, name }
}

fn obey(wire: &Wire, orders: Vec<Order>) {
    for order in orders {
        match order {
            Order::Tell(line, words) => wire.tell(line, words),
            Order::Close(line) => wire.close(line),
            Order::Show(_) | Order::Touch(_) | Order::Rest => {}
        }
    }
}

#[test]
fn a_guest_gets_slides_once_they_are_in() {
    let stage = stage();
    let mut call = stage.accept();
    assert_eq!(call.path, format!("/host?room={}", stage.keys.room()));
    stage.wire.begin(1, 3);
    for slide in 0..3 {
        stage.wire.describe(slide, (16.0, 9.0), None);
        let number = u8::try_from(slide).unwrap();
        stage
            .wire
            .picture(1, slide, Detail::Full, vec![number; 20_000]);
    }
    stage.wire.show(2);

    let mut guest = call.greet(&stage.keys);
    call.say(&mut guest, &Frame::Words(&join().write()));
    let Heard::Said(line, words) = stage.next() else {
        panic!("they asked to join");
    };
    assert_eq!(words, join());
    let view = View::new(1, 2, 3, onyx_talk::Scene::Slide).unwrap();
    let now = std::time::Instant::now();
    let mut host = Host::new(view, crate::HostName::default().into(), now);
    obey(&stage.wire, host.hear(line, words, now));
    // An offer from somebody at the door is not answered. The answer to the ping comes next.
    call.say(&mut guest, &Frame::Signal("v=0"));
    call.say(&mut guest, &Frame::Ping(5));
    let wait = FromHost::Wait.write();
    assert_eq!(
        Frame::read(&call.hear(&mut guest)),
        Some(Frame::Words(&wait))
    );
    assert_eq!(Frame::read(&call.hear(&mut guest)), Some(Frame::Pong(5)));

    let id = host.people()[0].id();
    obey(&stage.wire, host.admit(id, new_pass(), now));
    let (mut pieces, mut got, mut order) = (onyx_talk::Pieces::default(), 0, Vec::new());
    while order.len() < 3 {
        let data = call.hear(&mut guest);
        match Frame::read(&data).unwrap() {
            Frame::Piece(piece) => {
                got += 1;
                let piece = onyx_talk::Piece::read(piece).unwrap();
                order.extend(pieces.take(&piece).map(|it| it.slide));
            }
            Frame::Words(words) => {
                let words = FromHost::read(words).unwrap();
                got += u32::from(matches!(words, FromHost::Slide { .. }));
            }
            Frame::Signal(_) | Frame::Ping(_) | Frame::Pong(_) | Frame::Got(_) => {}
        }
        call.say(&mut guest, &Frame::Got(got));
    }
    assert_eq!(order, [2, 1, 0]);

    // The end is said to everybody, and to the meeting point.
    obey(&stage.wire, host.end());
    drop(stage.wire);
    // What was said before may still be on its way.
    let over =
        |data: &[u8]| matches!(Frame::read(data), Some(Frame::Words(it)) if it.contains("over"));
    while !over(&call.hear(&mut guest)) {}
    assert_eq!(call.read(), (GUEST, Vec::new()));
    assert_eq!(call.read(), (0, Vec::new()));
}

/// Whoever is in is asked without waiting for silence, and a slow answer shows.
#[test]
fn a_slow_guest_is_measured() {
    let stage = stage();
    let mut call = stage.accept();
    let mut guest = call.greet(&stage.keys);
    call.say(&mut guest, &Frame::Words(&join().write()));
    let Heard::Said(line, _) = stage.next() else {
        panic!("they asked to join");
    };
    let welcome = FromHost::Welcome {
        you: onyx_talk::GuestId(1),
        pass: new_pass(),
        acts: 0,
    };
    stage.wire.tell(line, welcome);
    let slow = Duration::from_millis(200);
    loop {
        let data = call.hear(&mut guest);
        if let Some(Frame::Ping(number)) = Frame::read(&data) {
            std::thread::sleep(slow);
            call.say(&mut guest, &Frame::Pong(number));
            break;
        }
    }
    let Heard::Measured(of, quality) = stage.next() else {
        panic!("the answer tells how slow it was");
    };
    assert_eq!((of, quality.way), (line, crate::Way::Meeting));
    assert!(quality.latency >= slow && quality.latency < slow * 5);
    assert_eq!(quality.loss, None, "nothing is lost there");
}

#[test]
fn whoever_talks_nonsense_is_sent_away() {
    let stage = stage();
    let mut call = stage.accept();
    // No key.
    call.send(GUEST, b"hello");
    // It was on its way when they were sent away, and is not somebody new.
    call.send(GUEST, b"again");
    assert!(matches!(stage.next(), Heard::Lost(_)));
    assert_eq!(call.read(), (GUEST, Vec::new()));
    // Another code.
    call.guest += 1;
    let mut guest = call.greet(&Keys::of(&crate::new_code()));
    call.say(&mut guest, &Frame::Words(&join().write()));
    assert!(matches!(stage.next(), Heard::Lost(_)));
    assert_eq!(call.read(), (call.guest, Vec::new()));
    // The right code, and then no message of a talk.
    call.guest += 1;
    let mut guest = call.greet(&stage.keys);
    call.say(&mut guest, &Frame::Words("{}"));
    assert!(matches!(stage.next(), Heard::Lost(_)));
    assert_eq!(call.read(), (call.guest, Vec::new()));
}

#[test]
fn the_meeting_point_is_called_again() {
    let stage = stage();
    let mut call = stage.accept();
    call.greet(&stage.keys);
    let before = call.proof.clone();
    drop(call);
    assert!(matches!(stage.next(), Heard::Lost(_)));
    assert_eq!(stage.next(), Heard::Away(NotMet::Silent));
    let call = stage.accept();
    assert_eq!(call.proof, before, "or it would not let us in again");
}
