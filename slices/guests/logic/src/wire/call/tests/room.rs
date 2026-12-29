//! A meeting point for one talk. It does what `web/meeting/worker.js` does.

use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tungstenite::handshake::server::{Request, Response};
use tungstenite::protocol::CloseFrame;
use tungstenite::{Message, WebSocket};

use crate::Address;

type Socket = WebSocket<TcpStream>;

/// What the test wants of the meeting point.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Wish {
    /// All guests lose their connection.
    CutGuests,
}

/// Passes on what is said until the test is over.
pub(super) struct Room {
    pub(super) address: Address,
    pub(super) wishes: mpsc::Sender<Wish>,
}

fn accept(tcp: TcpStream) -> (Socket, bool) {
    let mut is_host = false;
    let look = |request: &Request, answer: Response| {
        is_host = request.uri().path() == "/host";
        assert_eq!(request.headers().contains_key("onyx-proof"), is_host);
        Ok(answer)
    };
    let socket = tungstenite::accept_hdr(tcp, look).unwrap();
    socket.get_ref().set_nonblocking(true).unwrap();
    (socket, is_host)
}

/// What has come, and whether more can come.
fn read(socket: &mut Socket) -> (Vec<Vec<u8>>, bool) {
    let mut all = Vec::new();
    loop {
        match socket.read() {
            Ok(Message::Binary(data)) => all.push(data.to_vec()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(it)) if it.kind() == ErrorKind::WouldBlock => {
                return (all, true);
            }
            Err(_) => return (all, false),
        }
    }
}

fn end(socket: &mut Socket, code: u16) {
    let reason = "".into();
    let _ = socket.close(Some(CloseFrame {
        code: code.into(),
        reason,
    }));
    let _ = socket.flush();
}

fn serve(listener: &TcpListener, wishes: &mpsc::Receiver<Wish>) {
    let mut host: Option<Socket> = None;
    let mut guests: Vec<(u32, Socket)> = Vec::new();
    let mut number = 0;
    loop {
        match wishes.try_recv() {
            Ok(Wish::CutGuests) => guests.clear(),
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => return,
        }
        if let Ok((tcp, _)) = listener.accept() {
            tcp.set_nonblocking(false).unwrap();
            let (mut socket, is_host) = accept(tcp);
            if is_host {
                host = Some(socket);
            } else if host.is_none() {
                end(&mut socket, 4004);
            } else {
                number += 1;
                guests.push((number, socket));
            }
        }
        for data in host.as_mut().map_or_default(read).0 {
            let (to, rest) = data.split_first_chunk().unwrap();
            let to = u32::from_be_bytes(*to);
            if to == 0 {
                for (_, guest) in &mut guests {
                    end(guest, 4000);
                }
                host = None;
                break;
            }
            if let Some(at) = guests.iter().position(|(number, _)| *number == to) {
                if rest.is_empty() {
                    end(&mut guests[at].1, 4001);
                    guests.remove(at);
                } else {
                    let _ = guests[at].1.send(Message::binary(rest.to_vec()));
                }
            }
        }
        guests.retain_mut(|(number, guest)| {
            let (said, is_here) = read(guest);
            let mut pass = |data: &[u8]| {
                let message = [&number.to_be_bytes(), data].concat();
                if let Some(host) = &mut host {
                    let _ = host.send(Message::binary(message));
                }
            };
            for data in &said {
                pass(data);
            }
            if !is_here {
                pass(&[]);
            }
            is_here
        });
        thread::sleep(Duration::from_millis(1));
    }
}

pub(super) fn room() -> Room {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (wishes, all) = mpsc::channel();
    thread::spawn(move || serve(&listener, &all));
    Room {
        address: Address::parse(&address).unwrap(),
        wishes,
    }
}
