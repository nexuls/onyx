//! The test program itself is the helper here: it is started with the name of a test that
//! is otherwise ignored.

use std::io::{Read as _, Seek as _, Write as _};

use super::*;

const ANSWER: u64 = 8 << 20;

fn program(helper: &str) -> Program {
    let name = format!("confined::tests::{helper}");
    let arguments = [
        "--exact",
        &name,
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ];
    Program::this(&arguments).unwrap()
}

pub(super) fn file(content: &str) -> File {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(content.as_bytes()).unwrap();
    file
}

pub(super) fn patience(milliseconds: u64) -> Patience<'static> {
    let time = Duration::from_millis(milliseconds);
    Patience {
        time,
        given_up: &|| false,
    }
}

const LONG: u64 = 20_000;

pub(super) fn limits() -> Limits {
    let readable = vec![PathBuf::from("/usr")];
    Limits {
        memory: 1 << 30,
        answer: ANSWER,
        readable,
    }
}

/// Does what the request says, as a file with a flaw would make a library do.
fn answer(mut file: File, request: &[u8]) -> Reply {
    let mut body = Vec::new();
    file.read_to_end(&mut body).unwrap();
    match request {
        b"stack" => body.push(deeper(&[0; 64])),
        b"memory" => body = vec![1; 3 << 30],
        b"forever" => loop {
            std::hint::spin_loop();
        },
        b"panic" => panic!("as asked"),
        b"large" => body = vec![1; usize::try_from(ANSWER).unwrap() + 1],
        b"outside" => body = outside().into_bytes(),
        _ => body.make_ascii_uppercase(),
    }
    Reply {
        head: request.to_vec(),
        body,
    }
}

#[expect(unconditional_recursion, reason = "that is what it is for")]
fn deeper(room: &[u8; 64]) -> u8 {
    let more = [room[0].wrapping_add(1); 64];
    deeper(std::hint::black_box(&more)).wrapping_add(more[1])
}

/// What can still be reached. Nothing should be.
pub(super) fn outside() -> String {
    let mut found = Vec::new();
    if File::open("/etc/passwd").is_ok() {
        found.push("a file");
    }
    if std::fs::read_dir("/usr").is_err() {
        found.push("not even what was allowed");
    }
    if std::net::UdpSocket::bind("127.0.0.1:0").is_ok() {
        found.push("the network");
    }
    #[cfg(unix)]
    if std::os::unix::net::UnixDatagram::unbound().is_ok() {
        found.push("a socket");
    }
    if Command::new("/usr/bin/true").status().is_ok() {
        found.push("a program");
    }
    found.join(", ")
}

#[test]
#[ignore = "this is the helper of the other tests"]
fn helper() {
    serve(&limits(), answer);
}

#[test]
#[ignore = "this is the helper of the other tests"]
fn portable_helper() {
    portable::serve(&limits(), answer);
}

#[test]
fn a_helper_answers_again_and_again() {
    let mut helper = Confined::new(program("helper"), ANSWER);
    for (content, request) in [("one", "1"), ("", ""), ("three", "3")] {
        let reply = helper
            .ask(&file(content), request.as_bytes(), patience(LONG))
            .unwrap();
        assert_eq!(reply.body, content.to_uppercase().as_bytes());
        assert_eq!(reply.head, request.as_bytes());
    }
    helper.rest();
    assert!(helper.ask(&file("a"), b"", patience(LONG)).is_ok());
}

#[test]
fn a_file_that_ends_the_helper_does_not_hurt_the_next() {
    let mut helper = Confined::new(program("helper"), ANSWER);
    for request in ["stack", "memory", "panic", "large"] {
        // Nothing stops it elsewhere, and it takes 3 GB.
        if request == "memory" && !cfg!(target_os = "linux") {
            continue;
        }
        let result = helper.ask(&file(""), request.as_bytes(), patience(LONG));
        assert!(
            matches!(result, Err(AskError::Died)),
            "{request}: {result:?}"
        );
        let next = helper.ask(&file("next"), b"", patience(LONG)).unwrap();
        assert_eq!(next.body, b"NEXT");
    }
}

#[test]
fn nobody_waits_for_ever() {
    let mut helper = Confined::new(program("helper"), ANSWER);
    let late = helper.ask(&file(""), b"forever", patience(300));
    assert!(matches!(late, Err(AskError::Late)), "{late:?}");

    let given_up = Patience {
        given_up: &|| true,
        ..patience(LONG)
    };
    let result = helper.ask(&file(""), b"forever", given_up);
    assert!(matches!(result, Err(AskError::GivenUp)), "{result:?}");
    assert!(helper.ask(&file("a"), b"", patience(LONG)).is_ok());
}

#[cfg(target_os = "linux")]
#[test]
fn a_helper_reaches_nothing_outside() {
    let mut helper = Confined::new(program("helper"), ANSWER);
    let reply = helper.ask(&file(""), b"outside", patience(LONG)).unwrap();
    assert_eq!(String::from_utf8(reply.body).unwrap(), "");
}

#[test]
fn a_program_that_does_not_answer_is_not_blamed_on_the_file() {
    // Runs no test, and so says nothing.
    let mut helper = Confined::new(program("nothing"), ANSWER);
    let result = helper.ask(&file(""), b"", patience(LONG));
    if cfg!(target_os = "linux") {
        assert!(matches!(result, Err(AskError::NotStarted(_))), "{result:?}");
    } else {
        assert!(matches!(result, Err(AskError::Died)), "{result:?}");
    }
}

#[test]
fn the_way_for_other_systems_works_too() {
    let mut helper = portable::Confined::new(program("portable_helper"), ANSWER);
    let mut content = file("content");
    for _ in 0..2 {
        // The place in the file is shared, and must not matter.
        content.seek(io::SeekFrom::End(0)).unwrap();
        let reply = helper
            .ask(&content, b"\x00\xffhead", patience(LONG))
            .unwrap();
        assert_eq!(
            (&*reply.head, &*reply.body),
            (&b"\x00\xffhead"[..], &b"CONTENT"[..])
        );
    }
    for request in ["stack", "panic", "large"] {
        let result = helper.ask(&content, request.as_bytes(), patience(LONG));
        assert!(
            matches!(result, Err(AskError::Died)),
            "{request}: {result:?}"
        );
    }
    let late = helper.ask(&content, b"forever", patience(300));
    assert!(matches!(late, Err(AskError::Late)), "{late:?}");
    helper.rest();
}
