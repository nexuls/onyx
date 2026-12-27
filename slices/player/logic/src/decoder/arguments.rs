//! What `ffmpeg` has to be told for each [`Request`].

use std::fs::File;
use std::io::{self, Read as _};

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};

use super::Request;
use crate::film::{Colours, Film, Rate, Script, Size, Vision};
use crate::settings::Loudness;
use crate::stretch::RATE;

/// Recordings of the television have a whole picture at least so often, in seconds.
const EARLY: f64 = 1.0;

/// Makes quiet parts louder and loud ones quieter, but lets silence be silent. It looks two
/// seconds ahead, which decoding takes no time for, and keeps the number of samples.
const EVEN: &str = ",aformat=channel_layouts=stereo,dynaudnorm=f=250:g=15:m=8:r=0.12:t=0.003";

/// So much of a file with subtitles tells its encoding.
const ENOUGH: u64 = 1 << 20;

/// What stands before the film, and what behind it. `None` if the film has no such thing.
pub(super) fn arguments(film: &Film, request: Request) -> Option<(Vec<String>, Vec<String>)> {
    let (from, after): (_, Vec<_>) = match request {
        Request::Pictures { from, size, burnt } => {
            let vision = film.vision.as_ref()?;
            // Many files round the time of a picture, and exactly there it could be missed.
            let from = (from - vision.rate.time() / 3.0).max(0.0);
            let burnt = match burnt {
                Some(track) => Some(film.subtitles.get(track)?),
                None => None,
            };
            let burnt = burnt.filter(|it| it.script == Script::Pictures);
            let after = pictures(vision, size, burnt.map(|it| it.index));
            (from, after)
        }
        Request::Still { at, size } => {
            let vision = film.vision.as_ref()?;
            // Whole pictures are far faster to reach than those between them.
            let all = [
                "-skip_frame",
                "nokey",
                "-noaccurate_seek",
                "-threads",
                "1",
                "-ss",
            ];
            let before = strings(&all).chain([format!("{at:.6}")]).collect();
            return Some((before, one(vision.index, size, vision.colours)));
        }
        Request::Cover { size } => {
            return Some((Vec::new(), one(film.cover?.index, size, Colours::AsTold)));
        }
        Request::Words { track } => {
            let track = film.subtitles.get(track)?;
            let is_words = track.script == Script::Words;
            return is_words.then(|| (Vec::new(), words(&format!("0:{}", track.index))));
        }
        Request::Sound {
            from,
            track,
            loudness,
        } => {
            let index = film.sounds.get(track)?.index;
            // Fills gaps, so that the count of samples always tells the time.
            let mut filter = format!("aresample={RATE}:async=1:first_pts=0");
            match loudness {
                Loudness::AsMade => {}
                Loudness::Even => filter.push_str(EVEN),
            }
            let all = ["-map", &format!("0:{index}"), "-af", &filter, "-ac", "2"];
            (
                from,
                strings(&all)
                    .chain(strings(&["-f", "f32le", "pipe:1"]))
                    .collect(),
            )
        }
    };
    // What comes before is decoded and thrown away, which costs a little time.
    let early = if film.jumps_loosely {
        EARLY.min(from)
    } else {
        0.0
    };
    let jump = |to: f64| ["-ss".to_owned(), format!("{to:.6}")];
    let before = jump(from - early).into();
    let rest = (early > 0.0).then(|| jump(early)).into_iter().flatten();
    Some((before, rest.chain(after).collect()))
}

/// The encoding of a file with subtitles, if it has to be said. Older ones are in that of the
/// country they are from.
pub(super) fn encoding(file: &mut File) -> io::Result<Vec<String>> {
    let mut start = Vec::new();
    file.take(ENOUGH).read_to_end(&mut start)?;
    // Those with two bytes for each letter are recognised by `ffmpeg`.
    let is_wide = start.starts_with(&[0xff, 0xfe]) || start.starts_with(&[0xfe, 0xff]);
    let is_utf8 = match std::str::from_utf8(&start) {
        Ok(_) => true,
        // The last letter was cut in two.
        Err(error) => error.error_len().is_none(),
    };
    if is_wide || is_utf8 {
        return Ok(Vec::new());
    }
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    detector.feed(&start, true);
    let found = detector.guess(None, Utf8Detection::Deny);
    Ok(vec!["-sub_charenc".into(), found.name().to_owned()])
}

pub(super) fn words(stream: &str) -> Vec<String> {
    strings(&[
        "-map",
        stream,
        "-c:s",
        "srt",
        "-flush_packets",
        "1",
        "-f",
        "srt",
        "pipe:1",
    ])
    .collect()
}

fn strings(words: &[&str]) -> impl Iterator<Item = String> + use<> {
    let words: Vec<_> = words.iter().map(|&word| word.to_owned()).collect();
    words.into_iter()
}

fn scale(size: Size, colours: Colours) -> String {
    let colours = match colours {
        Colours::AsTold => "",
        Colours::High => ":in_color_matrix=bt709",
        Colours::Pq | Colours::Hlg => ":in_color_matrix=bt2020",
    };
    format!(
        "scale={}:{}:flags=bicubic{colours}",
        size.width(),
        size.height()
    )
}

/// Eight bits are too few for HDR: dark parts would have steps. See [`crate::dimmer`].
fn raw(colours: Colours) -> impl Iterator<Item = String> {
    let points = match colours {
        Colours::AsTold | Colours::High => "bgra",
        Colours::Pq | Colours::Hlg => "x2rgb10le",
    };
    strings(&["-pix_fmt", points, "-f", "rawvideo", "pipe:1"])
}

fn one(index: u32, size: Size, colours: Colours) -> Vec<String> {
    let (stream, filter) = (format!("0:{index}"), scale(size, colours));
    let all = ["-map", &stream, "-frames:v", "1", "-vf", &filter];
    strings(&all).chain(raw(colours)).collect()
}

fn pictures(vision: &Vision, size: Size, burnt: Option<u32>) -> Vec<String> {
    let Rate { pictures, seconds } = vision.rate;
    let filter = format!(
        "fps=fps={pictures}/{seconds}:start_time=0,{}",
        scale(size, vision.colours)
    );
    let film = format!("0:{}", vision.index);
    let all: Vec<_> = match burnt {
        None => strings(&["-map", &film, "-vf", &filter]).collect(),
        // Their canvas has the shape of the stored film, not always that of the shown one.
        Some(words) => {
            let canvas = format!("scale={}:{}", size.width(), size.height());
            let depth = if vision.is_bright() {
                ":format=yuv420p10"
            } else {
                ""
            };
            let graph = format!(
                "[{film}]{filter}[film];[0:{words}]{canvas}[words];\
                 [film][words]overlay=eof_action=pass{depth}[all]"
            );
            strings(&["-filter_complex", &graph, "-map", "[all]"]).collect()
        }
    };
    all.into_iter().chain(raw(vision.colours)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_subtitles_have_the_encoding_of_their_country() {
        let found = |bytes: &[u8]| {
            let tree = onyx_testkit::Tree::new(&[]);
            tree.write_bytes("a.srt", bytes);
            encoding(&mut File::open(tree.at("a.srt")).unwrap()).unwrap()
        };
        assert_eq!(found("Grüße, привет".as_bytes()), [""; 0]);
        assert_eq!(found(&[0xff, 0xfe, b'a', 0]), [""; 0]);
        // "Привет, как дела?" as Windows wrote it in Russia.
        let russian = [
            0xcf, 0xf0, 0xe8, 0xe2, 0xe5, 0xf2, b',', b' ', 0xea, 0xe0, 0xea, b' ', 0xe4, 0xe5,
            0xeb, 0xe0, b'?',
        ];
        assert_eq!(found(&russian), ["-sub_charenc", "windows-1251"]);
    }
}
