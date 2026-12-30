//! A release that exists only in a test, on a small server of this computer.

#![allow(
    missing_docs,
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::unwrap_used,
    reason = "only tests use it"
)]

use std::fmt::Write as _;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::thread;

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair as _};
use serde_json::json;
use sha2::{Digest as _, Sha256};

use crate::offer::{SIGNATURE, SUMS};
use crate::{Installed, Key, Source};

/// What is in the new version.
pub const NEW: &[u8] = b"the new version";

/// A pair of keys that nobody else has.
pub struct Signer(Ed25519KeyPair);

impl Signer {
    #[allow(clippy::new_without_default, reason = "each one is another")]
    pub fn new() -> Self {
        Self(Ed25519KeyPair::generate().unwrap())
    }

    pub fn key(&self) -> Key {
        Key(self.0.public_key().as_ref().try_into().unwrap())
    }

    pub(crate) fn sign(&self, text: &[u8]) -> Vec<u8> {
        self.0.sign(text).as_ref().to_vec()
    }
}

/// Answers with these files, and with "not found" for all others, until the test ends.
pub fn serve(files: Vec<(String, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let wanted = lines.next().unwrap().unwrap();
            // The rest of the question has to be read, or its sender takes it for a failure.
            lines.find(|line| line.as_ref().is_ok_and(String::is_empty));
            let path = wanted.split(' ').nth(1).unwrap();
            let (status, content) = match files.iter().find(|(name, _)| name == path) {
                Some((_, content)) => ("200 OK", content.as_slice()),
                None => ("404 Not Found", &b"nothing"[..]),
            };
            let length = content.len();
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            );
            // It may hang up early.
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(content);
        }
    });
    address
}

/// The release 9.0.0 for a copy that is installed like this. `sent` is what the server really
/// has, and it should be [`NEW`].
pub fn release(signer: &Signer, installed: &Installed, sent: &[u8]) -> Source {
    let name = installed.package("9.0.0".parse().unwrap()).unwrap();
    let mut sums = String::new();
    for byte in Sha256::digest(NEW) {
        write!(sums, "{byte:02x}").unwrap();
    }
    let sums = format!("{sums}  {name}\n").into_bytes();
    let names = [name.as_str(), SUMS, SIGNATURE];
    let files = names.map(|name| json!({"name": name, "size": NEW.len()}));
    let list = json!([{"tag_name": "v9.0.0", "assets": files}]);
    let signature = signer.sign(&sums);
    let below = |name: &str| format!("/download/v9.0.0/{name}");
    let server = serve(vec![
        ("/releases.json".into(), list.to_string().into_bytes()),
        (below(&name), sent.to_vec()),
        (below(SUMS), sums),
        (below(SIGNATURE), signature),
    ]);
    Source::at(&server, signer.key())
}
