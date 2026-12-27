//! With the real programs, where these are installed.

use std::io::{Seek as _, Write as _};

use super::*;

/// Two seconds of a grey picture and a tone, made by `ffmpeg` itself.
fn film(ffmpeg: &Ffmpeg) -> File {
    let mut film = tempfile::tempfile().unwrap();
    let picture = "color=gray:s=64x48:r=10:d=2";
    let tone = "sine=d=2:r=48000";
    let made = Command::new(&ffmpeg.ffmpeg)
        .args(["-v", "error", "-f", "lavfi", "-i", picture])
        .args(["-f", "lavfi", "-i", tone, "-c:v", "mpeg4", "-c:a", "flac"])
        .args(["-f", "matroska", "pipe:1"])
        .output()
        .unwrap();
    film.write_all(&made.stdout).unwrap();
    film.rewind().unwrap();
    film
}

#[test]
fn a_film_is_described_and_decoded() {
    let Some(ffmpeg) = Ffmpeg::installed() else {
        return;
    };
    let wanted = ["-of", "csv=p=0", "-show_entries", "stream=codec_name"];
    let described = ffmpeg.describe(film(&ffmpeg), &wanted).unwrap();
    assert_eq!(String::from_utf8(described).unwrap(), "mpeg4\nflac\n");

    let words = |words: &str| words.split(' ').map(String::from).collect::<Vec<_>>();
    let read = |after: &str| {
        let decoded = ffmpeg.decode(film(&ffmpeg), &words("-ss 1"), &words(after));
        let (_decoding, mut output) = decoded.unwrap();
        let mut read = Vec::new();
        output.read_to_end(&mut read).unwrap();
        read.len()
    };
    let pictures = read("-map 0:v -f rawvideo -pix_fmt gray pipe:1");
    assert_eq!(pictures, 64 * 48 * 10);
    assert_eq!(read("-map 0:a -ac 1 -f u8 pipe:1"), 48_000);
}

#[test]
fn other_files_are_not_opened_for_a_film() {
    let Some(ffmpeg) = Ffmpeg::installed() else {
        return;
    };
    let mut secret = tempfile::NamedTempFile::new().unwrap();
    io::copy(&mut film(&ffmpeg), &mut secret).unwrap();
    let mut list = tempfile::tempfile().unwrap();
    writeln!(
        list,
        "ffconcat version 1.0\nfile '{}'",
        secret.path().display()
    )
    .unwrap();
    list.rewind().unwrap();
    let wanted = ["-of", "csv=p=0", "-show_entries", "stream=codec_name"];
    assert_eq!(ffmpeg.describe(list, &wanted).unwrap(), [] as [u8; 0]);
}
