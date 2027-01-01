//! Loads an engine from a server that exists only here.

use std::io::{BufRead as _, BufReader, Cursor, Write as _};
use std::net::TcpListener;

use zip::write::SimpleFileOptions;

use super::*;

/// Answers each question with the file of that name.
fn serve(files: Vec<(&'static str, Vec<u8>)>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let wanted = lines.next().unwrap().unwrap();
            lines.find(|line| line.as_ref().is_ok_and(String::is_empty));
            let way = wanted.split(' ').nth(1).unwrap();
            let found = files.iter().find(|(name, _)| *name == way);
            let (status, content) = match found {
                Some((_, content)) => ("200 OK", content.as_slice()),
                None => ("404 Not Found", &b"nothing"[..]),
            };
            let length = content.len();
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(content);
        }
    });
    address
}

fn packed(files: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in files {
        let options = SimpleFileOptions::default().unix_permissions(0o755);
        zip.start_file(*name, options).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn list(address: &str) -> String {
    format!(
        r#"{{"channels": {{"Stable": {{"version": "159.0.1", "downloads": {{"{KIND}": [
            {{"platform": "other", "url": "x"}}, {{"platform": "ours", "url": "{address}"}}]}}}}}}}}"#
    )
}

fn place() -> (tempfile::TempDir, Locations) {
    let place = tempfile::tempdir().unwrap();
    let locations = Locations::inside(&AbsPath::parse(place.path()).unwrap());
    (place, locations)
}

#[test]
fn an_engine_is_loaded_and_can_go_again() {
    let (_place, locations) = place();
    let shell = format!("top/{KIND}");
    let zip = packed(&[(&shell, "program"), ("top/locales/en.pak", "words")]);
    let server = serve(vec![("/files/a.zip", zip)]);
    let files = format!("{server}/files/");
    let found = Download::read(&list(&format!("{files}a.zip")), &files, "ours").unwrap();
    assert_eq!(program(&locations), None);
    let mut heard = ByteSize::new(0);
    found
        .install(&locations, |bytes| {
            heard = bytes;
            true
        })
        .unwrap();
    assert_eq!(version(&locations).as_deref(), Some("159.0.1"));
    let program = program(&locations).unwrap();
    assert_eq!(std::fs::read_to_string(&program).unwrap(), "program");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            program.metadata().unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
    assert!(program.with_file_name("locales/en.pak").exists());
    Download::remove(&locations).unwrap();
    assert_eq!(version(&locations), None);
}

#[test]
fn what_is_broken_leaves_the_one_before() {
    let (place, locations) = place();
    let shell = format!("top/{KIND}");
    let server = serve(vec![
        ("/good.zip", packed(&[(&shell, "program")])),
        ("/other.zip", packed(&[("top/other", "x")])),
        ("/out.zip", packed(&[(&shell, "x"), ("../../../out", "x")])),
        ("/text.zip", b"no zip".to_vec()),
    ]);
    let load = |name: &str| {
        let found = Download {
            version: "2".into(),
            address: format!("{server}{name}"),
        };
        found.install(&locations, |_| true)
    };
    load("/good.zip").unwrap();
    for name in ["/other.zip", "/out.zip", "/text.zip"] {
        assert!(matches!(load(name), Err(Trouble::NoSense)), "{name}");
    }
    assert!(matches!(load("/none.zip"), Err(Trouble::NoAnswer)));
    assert!(program(&locations).is_some_and(|it| it.exists()));
    assert!(!place.path().join("out").exists());
}

#[test]
fn nothing_is_loaded_from_elsewhere() {
    let good = list(&format!("{FILES}1/a.zip"));
    assert!(Download::read(&good, FILES, "ours").is_some());
    assert!(Download::read(&good, FILES, "missing").is_none());
    for address in [
        "https://evil.org/a.zip",
        "http://storage.googleapis.com/a.zip",
    ] {
        assert!(Download::read(&list(address), FILES, "ours").is_none());
    }
    assert!(Download::read("{}", FILES, "ours").is_none());
}
