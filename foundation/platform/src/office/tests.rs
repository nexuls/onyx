//! With the real `LibreOffice` and `bwrap`, where these are installed.

use std::time::{Duration, Instant};

use super::*;

fn wait(mut converting: Converting) -> ExitStatus {
    let start = Instant::now();
    loop {
        if let Some(status) = converting.ended().unwrap() {
            return status;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "no end");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn room(content: &str) -> tempfile::TempDir {
    let room = tempfile::tempdir().unwrap();
    let mut file = std::fs::File::create_new(room.path().join("a.txt")).unwrap();
    file.write_all(content.as_bytes()).unwrap();
    room
}

fn conversion(room: &tempfile::TempDir) -> Conversion<'_> {
    Conversion {
        room: room.path(),
        document: "a.txt",
        filter: "pdf",
    }
}

#[test]
fn a_text_becomes_a_pdf() {
    let Some(office) = Office::installed() else {
        return;
    };
    let room = room("hello");
    assert!(wait(office.convert(conversion(&room)).unwrap()).success());
    let pdf = std::fs::read(room.path().join("out/a.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
}

/// Few computers have it. Where it is, this is the only way that nobody else tries.
#[cfg(target_os = "linux")]
#[test]
fn the_one_from_flatpak_sees_only_its_room() {
    let mut places = in_path("flatpak").into_iter();
    let Some(program) = places.find(|place| place.is_file()) else {
        return;
    };
    if !flatpak::is_installed() {
        return;
    }
    let (outside, room) = (room("secret"), room("hello"));
    let office = Office(Starter::Flatpak(program));
    assert!(wait(office.convert(conversion(&room)).unwrap()).success());
    let pdf = std::fs::read(room.path().join("out/a.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    // Another document is not there for it.
    let (secret, room) = (outside.path().join("a.txt"), self::room(""));
    let other = Conversion {
        document: secret.to_str().unwrap(),
        ..conversion(&room)
    };
    wait(office.convert(other).unwrap());
    assert!(!room.path().join("out/a.pdf").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn a_locked_in_program_sees_only_its_room() {
    if !can_lock_in() {
        return;
    }
    let outside = room("secret");
    let room = room("hello");
    let sees = |script: &str| {
        let mut command = locked_in(Path::new("/bin/sh"), room.path()).unwrap();
        command.args(["-c", script]).status().unwrap().success()
    };
    assert!(sees("test -f /work/a.txt && touch /work/new"));
    assert!(!sees("touch /usr/new 2>/dev/null"));
    let secret = outside.path().join("a.txt");
    assert!(!sees(&format!("test -e {}", secret.display())));
    // Only itself, and no way to another computer.
    assert!(sees("test $(grep -c : /proc/net/dev) = 1"));
}

#[cfg(target_os = "linux")]
#[test]
fn nothing_goes_on_after_it_was_dropped() {
    let room = room("");
    let mut command = Command::new("sh");
    let alive = room.path().join("alive");
    // The second program is started by the first, as with LibreOffice.
    command
        .args(["-c", "(sleep 1; touch \"$0\") & wait"])
        .arg(&alive);
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    drop(Converting(command.spawn().unwrap()));
    std::thread::sleep(Duration::from_millis(1300));
    assert!(!alive.exists());
}

#[test]
fn addresses_have_no_spaces() {
    let address = address(Path::new("/tmp/my files/50%"));
    assert_eq!(address, "file:///tmp/my%20files/50%25");
}
