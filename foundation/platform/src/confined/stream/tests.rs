//! As in the tests of the other helpers, the test program itself is the helper.

use std::time::Duration;

use super::super::tests::{file, limits, outside, patience};
use super::*;

const LONG: u64 = 20_000;

fn start(content: &str, request: &[u8]) -> Stream {
    let name = "confined::stream::tests::helper";
    let more = ["--ignored", "--nocapture", "--test-threads=1"];
    let program = Program::this(&[&["--exact", name], &more[..]].concat()).unwrap();
    Stream::start(&program, &file(content), request).unwrap()
}

fn answer(mut file: File, request: &[u8], outlet: &mut Outlet) -> io::Result<()> {
    let mut content = Vec::new();
    file.read_to_end(&mut content)?;
    match request {
        b"much" => {
            let piece = vec![7; LARGEST_PIECE];
            for _ in 0..64 {
                outlet.send(&[&piece])?;
            }
        }
        b"too large" => outlet.send(&[&vec![0; LARGEST_PIECE], &[0]])?,
        b"lie" => outlet.0.write_all(&(END - 1).to_le_bytes())?,
        b"panic" => {
            outlet.send(&[b"before"])?;
            outlet.flush()?;
            panic!("as asked");
        }
        b"silence" => thread::sleep(Duration::from_mins(5)),
        b"outside" => outlet.send(&[outside().as_bytes()])?,
        _ => {
            outlet.send(&[&content, b" and ", request])?;
            outlet.send(&[])?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "this is the helper of the other tests"]
fn helper() {
    serve_stream(&limits(), answer);
}

#[test]
fn pieces_come_in_order_and_end() {
    // Longer than what a pipe holds.
    let request = "?".repeat(200_000);
    let mut stream = start("content", request.as_bytes());
    let mut next = || stream.next(patience(LONG)).unwrap();
    assert_eq!(next(), Some(format!("content and {request}").into_bytes()));
    assert_eq!(next(), Some(Vec::new()));
    assert_eq!((next(), next()), (None, None));
}

#[test]
fn more_comes_through_than_may_wait() {
    let mut stream = start("", b"much");
    let mut length = 0;
    while let Some(piece) = stream.next(patience(LONG)).unwrap() {
        assert!(piece.iter().all(|byte| *byte == 7));
        length += piece.len();
    }
    assert_eq!(length, 64 * LARGEST_PIECE);
    // Nobody takes the rest, and the helper has to end all the same.
    drop(start("", b"much"));
}

#[test]
fn a_helper_that_breaks_down_is_no_end() {
    let mut stream = start("", b"panic");
    assert_eq!(
        stream.next(patience(LONG)).unwrap(),
        Some(b"before".to_vec())
    );
    for mut stream in [stream, start("", b"too large"), start("", b"lie")] {
        let result = stream.next(patience(LONG));
        assert!(matches!(result, Err(AskError::Died)), "{result:?}");
    }
}

#[test]
fn nobody_waits_for_a_silent_helper() {
    let late = start("", b"silence").next(patience(200));
    assert!(matches!(late, Err(AskError::Late)), "{late:?}");
    let given_up = Patience {
        given_up: &|| true,
        ..patience(LONG)
    };
    let result = start("", b"silence").next(given_up);
    assert!(matches!(result, Err(AskError::GivenUp)), "{result:?}");
}

#[test]
fn a_program_that_says_nothing_was_not_started() {
    let program = Program::this(&["--exact", "nothing"]).unwrap();
    let result = Stream::start(&program, &file(""), b"");
    assert!(matches!(result, Err(AskError::NotStarted(_))), "{result:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn it_reaches_nothing_outside() {
    let found = start("", b"outside").next(patience(LONG)).unwrap();
    assert_eq!(String::from_utf8(found.unwrap()).unwrap(), "");
}
