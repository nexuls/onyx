//! With films that are made up, in real time but without a loudspeaker.

use onyx_core::AbsPath;
use onyx_testkit::Tree;

use super::opening::frame;
use super::*;
use crate::decoder::Request;
use crate::testing::{MadeUp, PICTURES as RATE};

mod breaking;

/// The number of a picture, which its first bytes tell.
type Number = u16;

struct Trial {
    player: Player<Number>,
    tree: Tree,
}

const FILM: &str = "seconds 20\npicture 16 16\nsound\nchapter 0 A\nchapter 5 B\nchapter 12 C";

fn trial(text: &str, from: u64) -> Trial {
    let tree = Tree::new(&[]);
    tree.write("a.mp4", text);
    let path = AbsPath::parse(tree.at("a.mp4")).unwrap();
    let film = Arc::new(MadeUp.film(&path).unwrap());
    let make: Make<Number> = Arc::new(|size, bytes| {
        assert_eq!(size.bytes(), bytes.len());
        Some(u16::from_le_bytes([bytes[0], bytes[1]]))
    });
    let look = Look {
        size: Size::new(16, 16).unwrap(),
        speed: Speed::NORMAL,
        volume: Volume::default(),
        loudness: Loudness::AsMade,
    };
    let decoder = Arc::new(MadeUp);
    let from = Duration::from_secs(from);
    let player = Player::new((decoder, path, film), make, look, Output::Nobody, from);
    Trial { player, tree }
}

impl Trial {
    /// Draws frames until something is so.
    fn until(&mut self, is_so: impl Fn(&Player<Number>) -> bool) {
        let start = Instant::now();
        while !is_so(&self.player) {
            self.player.tick(Instant::now());
            assert!(start.elapsed() < Duration::from_secs(20), "it never came");
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    fn run_for(&mut self, milliseconds: u64) {
        let end = Instant::now() + Duration::from_millis(milliseconds);
        self.until(|_| Instant::now() >= end);
    }

    fn number(&self) -> u32 {
        self.player.picture().copied().unwrap().into()
    }

    /// How far the picture is from the place, in pictures.
    fn error(&self) -> f64 {
        self.player.place().as_secs_f64() * f64::from(RATE) - f64::from(self.number())
    }
}

#[test]
fn the_picture_follows_the_sound_at_every_speed() {
    for speed in [Speed::NORMAL, Speed::NORMAL.slower().slower(), Speed::TWICE] {
        let mut trial = trial(FILM, 3);
        trial.until(|it| it.picture().is_some());
        assert_eq!((trial.number(), trial.player.state()), (90, State::Paused));
        trial.player.set_speed(speed);
        trial.player.play();
        trial.until(|it| it.state() == State::Playing && it.stats().shown > 5);
        let (start, before) = (Instant::now(), trial.player.place());
        for _ in 0..8 {
            trial.run_for(50);
            assert!((-1.0..=2.5).contains(&trial.error()), "{}", trial.error());
        }
        let passed = trial.player.place().as_secs_f64() - before.as_secs_f64();
        let expected = start.elapsed().as_secs_f64() * speed.factor();
        assert!((passed - expected).abs() < 0.06, "{passed} for {expected}");
    }
}

#[test]
fn a_pause_stands_still_and_goes_on_there() {
    let mut trial = trial(FILM, 0);
    trial.player.play();
    trial.until(|it| it.place() > Duration::from_millis(200));
    trial.player.pause();
    let (place, number) = (trial.player.place(), trial.number());
    trial.run_for(80);
    assert_eq!((trial.player.place(), trial.number()), (place, number));
    assert!(!trial.player.is_moving());
    let start = Instant::now();
    trial.player.toggle();
    trial.run_for(60);
    // A busy computer may take longer, but the film never gets ahead.
    let passed = trial.player.place().saturating_sub(place);
    let most = start.elapsed() + Duration::from_millis(70);
    assert!(passed < most, "{passed:?} of {most:?}");
    trial.until(|it| it.place() > place);
}

#[test]
fn jumps_show_their_place_at_once_and_only_the_last_one_counts() {
    let mut trial = trial(FILM, 0);
    trial.player.play();
    trial.until(|it| it.state() == State::Playing);
    for seconds in [4, 6, 10] {
        trial.player.seek(Duration::from_secs(seconds));
        assert_eq!(trial.player.place(), Duration::from_secs(seconds));
        assert_ne!(trial.player.state(), State::Paused);
        trial.player.tick(Instant::now());
    }
    let there = Duration::from_secs(10);
    trial.until(|it| it.jump.is_none() && it.state() == State::Playing);
    trial.until(|it| it.place() > there);
    assert!((300..320).contains(&trial.number()));
    trial.player.seek_by(-100.0);
    assert_eq!(trial.player.place(), Duration::ZERO);
    trial.player.seek_to_part(0.5);
    assert_eq!(trial.player.place(), there);
    // The start of this chapter, and just after that the one before.
    trial.player.seek_chapter(false);
    assert_eq!(trial.player.place(), Duration::from_secs(5));
    trial.player.seek_chapter(false);
    assert_eq!(trial.player.place(), Duration::ZERO);
    trial.player.seek_chapter(true);
    assert_eq!(trial.player.place(), Duration::from_secs(5));
}

#[test]
fn the_end_can_be_begun_again() {
    let mut trial = trial("seconds 2\npicture 16 16", 0);
    trial.player.play();
    trial.player.seek(Duration::from_secs(9));
    trial.until(|it| it.state() == State::Ended);
    assert_eq!(trial.number(), 59);
    assert_eq!(trial.player.place(), Duration::from_secs(2));
    assert!(!trial.player.is_moving());
    trial.player.toggle();
    trial.until(|it| it.state() == State::Playing);
    trial.run_for(50);
    assert!(trial.number() < 30);
}

#[test]
fn single_pictures_go_both_ways() {
    let mut trial = trial(FILM, 4);
    trial.until(|it| it.picture().is_some() && !it.is_moving());
    trial.player.step_on();
    trial.player.step_on();
    assert_eq!(trial.number(), 122);
    for expected in [121, 120] {
        trial.player.step_back();
        assert_eq!(trial.number(), expected);
    }
    // Those before have to be fetched, once for many.
    trial.player.step_back();
    trial.until(|it| !it.is_moving());
    assert_eq!(trial.number(), 119);
    trial.player.step_back();
    assert_eq!(trial.number(), 118);
    for expected in [119, 120, 121] {
        trial.player.step_on();
        assert_eq!(trial.number(), expected);
    }
    assert_eq!(trial.player.state(), State::Paused);
    trial.player.play();
    trial.run_for(150);
    assert!(trial.number() > 121 && (-1.0..=2.5).contains(&trial.error()));
}

#[test]
fn another_size_does_not_interrupt_it() {
    let mut trial = trial(FILM, 0);
    trial.player.play();
    trial.until(|it| it.stats().shown > 5);
    let size = Size::new(8, 8).unwrap();
    trial.player.set_size(size);
    let mut last = trial.number();
    while trial.player.resized.is_some() {
        trial.run_for(10);
        assert_eq!(trial.player.state(), State::Playing);
        let now = trial.number();
        assert!((last..last + 4).contains(&now), "{last} to {now}");
        last = now;
    }
    trial.run_for(200);
    assert!((-1.0..=2.5).contains(&trial.error()));
    // Also while it stands still.
    trial.player.pause();
    let before = trial.number();
    trial.player.set_size(Size::new(4, 4).unwrap());
    trial.until(|it| !it.is_moving());
    assert_eq!(trial.number(), before);
}

#[test]
fn music_plays_without_pictures_and_silent_films_without_sound() {
    for text in ["seconds 1\nsound", "seconds 1\npicture 16 16"] {
        let mut trial = trial(text, 0);
        trial.player.play();
        trial.until(|it| it.state() == State::Playing);
        assert_eq!(trial.player.picture().is_some(), text.contains("picture"));
        let start = Instant::now();
        trial.until(|it| it.state() == State::Ended);
        let time = start.elapsed().as_secs_f64();
        assert!((0.85..1.4).contains(&time), "{time}");
    }
}

#[test]
fn a_file_that_is_gone_says_so() {
    let mut trial = trial(FILM, 0);
    trial.tree.remove("a.mp4");
    trial.until(|it| it.state() == State::Failed);
    assert!(matches!(trial.player.error(), Some(PlayError::Closed(_))));
    // Trying again changes nothing.
    trial.player.toggle();
    trial.player.tick(Instant::now());
    trial.until(|it| it.state() == State::Failed);
}

/// With the real `ffmpeg`, where that is installed: a flash and a beep in each second.
#[test]
fn both_decoders_begin_at_the_same_place() {
    let Some(ffmpeg) = onyx_platform::ffmpeg::Ffmpeg::installed() else {
        return;
    };
    let folder = tempfile::tempdir().unwrap();
    let flash = "color=black:s=64x64:r=30:d=6,drawbox=c=white:t=fill:enable='lt(mod(t,1),0.1)'";
    let beep = "aevalsrc='if(lt(mod(t,1),0.1),0.8*sin(2*PI*1000*t),0)':d=6:s=44100";
    for (name, codecs) in [
        ("a.mp4", ["-c:v", "libx264", "-c:a", "aac"]),
        ("a.mkv", ["-c:v", "mpeg4", "-c:a", "flac"]),
        ("a.ts", ["-c:v", "mpeg2video", "-c:a", "mp2"]),
    ] {
        let path = folder.path().join(name);
        let made = std::process::Command::new("ffmpeg")
            .args([
                "-v", "quiet", "-f", "lavfi", "-i", flash, "-f", "lavfi", "-i", beep,
            ])
            .args(codecs)
            .args(["-pix_fmt", "yuv420p", "-g", "25"])
            .arg(&path)
            .status();
        // Some builds lack a codec.
        if !made.is_ok_and(|status| status.success()) {
            continue;
        }
        let path = AbsPath::parse(path).unwrap();
        let film = ffmpeg.film(&path).unwrap();
        for from in [0.0, 2.5] {
            let read = |request| {
                let mut bytes = Vec::new();
                let mut opened = ffmpeg.open(&path, &film, request).unwrap();
                opened.output.read_to_end(&mut bytes).unwrap();
                bytes
            };
            let size = Size::new(2, 2).unwrap();
            let pictures = read(Request::Pictures {
                from,
                size,
                burnt: None,
            });
            let [sound, even] = [Loudness::AsMade, Loudness::Even].map(|loudness| {
                read(Request::Sound {
                    from,
                    track: 0,
                    loudness,
                })
            });
            // The count tells the time.
            assert_eq!(sound.len(), even.len(), "{name} {from}");
            // Where the first second after the start begins.
            let after = |place: f64| place > 0.4 || from > 0.0;
            let mut seen = (0_u32..).zip(pictures.as_chunks::<16>().0);
            let seen = seen.find_map(|(at, it)| {
                let at = f64::from(at) / 30.0;
                (it[0] > 200 && after(at)).then_some(at)
            });
            let mut heard = (0_u32..).zip(sound.as_chunks::<8>().0.iter().copied().map(frame));
            let heard = heard.find_map(|(at, it)| {
                let at = f64::from(at) / 48_000.0;
                (it[0].abs() > 0.3 && after(at)).then_some(at)
            });
            let (seen, heard) = (seen.unwrap(), heard.unwrap());
            let expected = if from > 0.0 { 0.5 } else { 1.0 };
            assert!((seen - expected).abs() < 0.035, "{name} {from}: {seen}");
            assert!((heard - expected).abs() < 0.035, "{name} {from}: {heard}");
        }
    }
}
