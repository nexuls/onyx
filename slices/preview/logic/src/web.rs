//! [`fetch`]: reads a picture from the web, after the user has asked for it.
//!
//! The installed `curl` does it, as git and films are left to programs of their own
//! ([0016](../../../../.agents/decisions/0016-curl.md)). It gets no settings, cookies or
//! passwords of the user, and what it brings is not trusted: only a helper looks into it.

use std::fs::File;
use std::io::{self, Seek as _};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

/// Larger ones are no pictures for a text.
const MOST: u64 = 32 << 20;

/// After this time, nobody waits any more.
const SECONDS: &str = "20";

/// Between two looks at whether it is done.
const GLANCE: Duration = Duration::from_millis(20);

/// Brings the content into a file without a name, which is gone once it is closed. Blocks.
pub(crate) fn fetch(address: &str, given_up: impl Fn() -> bool) -> io::Result<File> {
    fetch_with(Command::new("curl"), address, given_up)
}

fn fetch_with(mut curl: Command, address: &str, given_up: impl Fn() -> bool) -> io::Result<File> {
    let mut file = tempfile::tempfile()?;
    let most = MOST.to_string();
    let child = onyx_platform::without_console(&mut curl)
        // Has to be the first: the settings of the user may do anything.
        .arg("--disable")
        .args(["--silent", "--fail", "--globoff", "--location"])
        .args(["--max-redirs", "5", "--max-time", SECONDS])
        .args(["--max-filesize", &most])
        // An address may lead on to a file of this computer, or to a mail server.
        .args(["--proto", "=http,https", "--proto-redir", "=http,https"])
        .args(["--url", address])
        .stdin(Stdio::null())
        .stdout(file.try_clone()?)
        .stderr(Stdio::null())
        .spawn()?;
    let mut child = Running(child);
    let status = loop {
        if let Some(status) = child.0.try_wait()? {
            break status;
        }
        // Servers need not say how much they send.
        if given_up() || file.metadata()?.len() > MOST {
            return Err(io::ErrorKind::Interrupted.into());
        }
        thread::sleep(GLANCE);
    };
    if !status.success() {
        return Err(io::Error::other(format!("curl ended with {status}")));
    }
    file.rewind()?;
    Ok(file)
}

/// Never left alone, whatever happens here.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        // Fails when it has ended, which is fine.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;

    use super::*;

    /// Answers one request on this computer.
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
        let mut text = String::new();
        let mut file = fetch(&address, || false).unwrap();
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
        assert!(fetch(&address, || false).is_err());
        asked.join().unwrap();
        assert!(fetch("file:///etc/hostname", || false).is_err());
    }

    #[test]
    fn what_nobody_wants_any_more_is_given_up() {
        let mut slow = Command::new("sh");
        slow.args(["-c", "sleep 60"]);
        let start = std::time::Instant::now();
        assert!(fetch_with(slow, "http://a.example", || true).is_err());
        assert!(start.elapsed() < Duration::from_secs(10));
    }
}
