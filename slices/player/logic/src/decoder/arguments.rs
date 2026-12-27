//! What `ffmpeg` has to be told for each [`Request`].

use super::Request;
use crate::film::{Film, Rate, Size, Vision};
use crate::stretch::RATE;

/// Recordings of the television have a whole picture at least so often, in seconds.
const EARLY: f64 = 1.0;

/// What stands before the film, and what behind it. `None` if the film has no such thing.
pub(super) fn arguments(film: &Film, request: Request) -> Option<(Vec<String>, Vec<String>)> {
    let (from, after): (_, Vec<_>) = match request {
        Request::Pictures { from, size } => {
            let vision = film.vision.as_ref()?;
            // Many files round the time of a picture, and exactly there it could be missed.
            let from = (from - vision.rate.time() / 3.0).max(0.0);
            (from, pictures(vision, size))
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
            return Some((before, one(vision.index, size, vision.guess_colours)));
        }
        Request::Cover { size } => {
            return Some((Vec::new(), one(film.cover?.index, size, false)));
        }
        Request::Sound { from, track } => {
            let index = film.sounds.get(track)?.index;
            // Fills gaps, so that the count of samples always tells the time.
            let filter = format!("aresample={RATE}:async=1:first_pts=0");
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

fn strings(words: &[&str]) -> impl Iterator<Item = String> + use<> {
    let words: Vec<_> = words.iter().map(|&word| word.to_owned()).collect();
    words.into_iter()
}

fn scale(size: Size, guess_colours: bool) -> String {
    let colours = if guess_colours {
        ":in_color_matrix=bt709"
    } else {
        ""
    };
    format!(
        "scale={}:{}:flags=bicubic{colours}",
        size.width(),
        size.height()
    )
}

const RAW: [&str; 5] = ["-pix_fmt", "bgra", "-f", "rawvideo", "pipe:1"];

fn one(index: u32, size: Size, guess_colours: bool) -> Vec<String> {
    let (stream, filter) = (format!("0:{index}"), scale(size, guess_colours));
    let all = ["-map", &stream, "-frames:v", "1", "-vf", &filter];
    strings(&all).chain(strings(&RAW)).collect()
}

fn pictures(vision: &Vision, size: Size) -> Vec<String> {
    let Rate { pictures, seconds } = vision.rate;
    let filter = format!(
        "fps=fps={pictures}/{seconds}:start_time=0,{}",
        scale(size, vision.guess_colours)
    );
    let stream = format!("0:{}", vision.index);
    let all = strings(&["-map", &stream, "-vf", &filter]);
    all.chain(strings(&RAW)).collect()
}
