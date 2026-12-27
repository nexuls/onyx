//! With films that are made up, and with the real program where it is installed.

use std::process::Command;
use std::time::Instant;

use onyx_testkit::Tree;

use super::*;
use crate::testing::MadeUp;

fn all(mut subtitles: Subtitles) -> Vec<String> {
    let start = Instant::now();
    while subtitles.gather() {
        assert!(start.elapsed() < Duration::from_secs(10), "they never came");
        std::thread::sleep(Duration::from_millis(1));
    }
    let words = |cue: &Cue| cue.runs.iter().map(|run| run.text.as_str()).collect();
    subtitles.cues.iter().map(words).collect()
}

#[test]
fn words_are_found_by_their_place() {
    let tree = Tree::new(&["a.mp4 = seconds 20\nsound\nsubtitles eng"]);
    let path = AbsPath::parse(tree.at("a.mp4")).unwrap();
    let film = Arc::new(MadeUp.film(&path).unwrap());
    let mut subtitles = Subtitles::read(Arc::new(MadeUp), &path, &film, Source::Inside(0));
    while subtitles.gather() {
        std::thread::sleep(Duration::from_millis(1));
    }
    let at = |seconds| subtitles.at(Duration::from_secs(seconds)).count();
    assert_eq!([0, 1, 4, 5, 6, 9].map(at), [0, 1, 1, 0, 1, 0]);
}

#[test]
fn ffmpeg_reads_them_in_and_beside_a_film() {
    let Some(decoder) = crate::decoder() else {
        return;
    };
    let tree = Tree::new(&["a.srt = 1\n00:00:00,500 --> 00:00:01,000\n<b>Hello</b>\n"]);
    // "Où ça ?" in the encoding of old Windows in France.
    let mut french =
        b"1\n00:00:00,500 --> 00:00:01,000\nO\xf9 est pass\xe9 le gar\xe7on ?\n".to_vec();
    french.push(b'\n');
    tree.write_bytes("a.fr.srt", &french);
    let made = Command::new("ffmpeg")
        .args([
            "-v",
            "quiet",
            "-f",
            "lavfi",
            "-i",
            "color=s=32x32:d=2",
            "-i",
        ])
        .arg(tree.at("a.srt"))
        .args(["-c:v", "mpeg4", "-c:s", "ass"])
        .arg(tree.at("a.mkv"))
        .status();
    assert!(made.unwrap().success());
    let path = |name| AbsPath::parse(tree.at(name)).unwrap();
    let film = Arc::new(decoder.film(&path("a.mkv")).unwrap());
    let read = |source| {
        let (decoder, path) = (Arc::clone(&decoder), path("a.mkv"));
        all(Subtitles::read(decoder, &path, &film, source))
    };
    assert_eq!(read(Source::Inside(0)), ["Hello"]);
    let beside = subtitles_beside(&path("a.mkv"));
    let names: Vec<_> = beside.iter().map(|it| it.name.as_deref()).collect();
    assert_eq!(names, [None, Some("fr")]);
    let french = Source::Beside(beside[1].path.clone());
    assert_eq!(read(french), ["Où est passé le garçon ?"]);
}
