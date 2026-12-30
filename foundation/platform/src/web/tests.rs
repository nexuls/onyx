//! Tests with a server on this computer.

use std::io::{Read as _, Seek as _, Write as _};
use std::net::TcpListener;

use super::*;

const LIMITS: Limits = Limits {
    most: 1 << 20,
    patience: Patience::Seconds(20),
    redirection: Redirection::Anywhere,
};

/// Answers one request.
fn server(answer: &'static str) -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/a.png", listener.local_addr().unwrap());
    let asked = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0; 2048];
        let length = stream.read(&mut request).unwrap();
        stream.write_all(answer.as_bytes()).unwrap();
        String::from_utf8_lossy(&request[..length]).into_owned()
    });
    (address, asked)
}

fn has_curl() -> bool {
    Command::new("curl").arg("--version").output().is_ok()
}

#[test]
fn the_content_comes_and_nothing_is_told() {
    if !has_curl() {
        return;
    }
    let (address, asked) =
        server("HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello");
    let mut file = tempfile::tempfile().unwrap();
    load(&address, LIMITS, &file, |_| true).unwrap();
    let mut text = String::new();
    file.rewind().unwrap();
    file.read_to_string(&mut text).unwrap();
    assert_eq!(text, "hello");
    let asked = asked.join().unwrap().to_lowercase();
    assert!(
        !asked.contains("cookie") && !asked.contains("onyx"),
        "{asked}"
    );
}

#[test]
fn nothing_leads_from_the_web_to_a_file() {
    if !has_curl() {
        return;
    }
    let (address, asked) = server(
        "HTTP/1.1 302 Found\r\nLocation: file:///etc/hostname\r\nContent-Length: 0\r\n\
         Connection: close\r\n\r\n",
    );
    let file = tempfile::tempfile().unwrap();
    assert!(load(&address, LIMITS, &file, |_| true).is_err());
    asked.join().unwrap();
    assert!(load("file:///etc/hostname", LIMITS, &file, |_| true).is_err());
}

#[test]
fn what_is_too_large_or_unwanted_is_given_up() {
    let file = tempfile::tempfile().unwrap();
    let slow = || {
        let mut slow = Command::new("sh");
        slow.args(["-c", "head -c 100 /dev/zero; exec sleep 60"]);
        slow
    };
    let start = std::time::Instant::now();
    let result = load_with(slow(), "http://a.example", LIMITS, &file, |_| false);
    assert!(matches!(result, Err(LoadError::Stopped)), "{result:?}");
    let little = Limits { most: 10, ..LIMITS };
    let result = load_with(slow(), "http://a.example", little, &file, |_| true);
    assert!(matches!(result, Err(LoadError::TooLarge)), "{result:?}");
    assert!(start.elapsed() < Duration::from_secs(20));
}
