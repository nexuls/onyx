//! Reads what `ffprobe` tells about a file into a [`Film`].
//!
//! It repeats what the file claims, so every number is checked here, once.

use std::time::Duration;

use serde::Deserialize;

use crate::film::{
    Chapter, Colours, Cover, Film, Rate, Script, Size, SoundTrack, SubtitleTrack, Turned, Vision,
};

/// What has to be asked for.
pub(crate) const QUESTION: [&str; 5] = [
    "-of",
    "json",
    "-show_format",
    "-show_streams",
    "-show_chapters",
];

/// A bar with more parts could not be read, and nobody has made them by hand.
const MOST_CHAPTERS: usize = 1000;

/// Television in high definition, and everything after it, has other colours than before.
const HIGH: u32 = 720;

#[derive(Deserialize)]
struct Told {
    #[serde(default)]
    streams: Vec<Stream>,
    #[serde(default)]
    chapters: Vec<Part>,
    #[serde(default)]
    format: Format,
}

#[derive(Default, Deserialize)]
struct Format {
    #[serde(rename = "format_name")]
    names: Option<String>,
    duration: Option<String>,
    #[serde(default)]
    tags: Tags,
}

#[derive(Deserialize)]
struct Stream {
    index: u32,
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    sample_aspect_ratio: Option<String>,
    avg_frame_rate: Option<String>,
    r_frame_rate: Option<String>,
    color_space: Option<String>,
    color_transfer: Option<String>,
    duration: Option<String>,
    #[serde(default)]
    disposition: Disposition,
    #[serde(default)]
    tags: Tags,
    #[serde(default)]
    side_data_list: Vec<Side>,
}

#[derive(Default, Deserialize)]
struct Disposition {
    #[serde(default)]
    attached_pic: u8,
    #[serde(default)]
    default: u8,
}

/// Files of these formats say how long they are. For others `ffprobe` guesses it from their
/// size, and songs of uneven density are then far off.
const EXACT: [&str; 6] = ["matroska", "mov", "avi", "asf", "flac", "wav"];

/// Some formats write the names in large letters.
#[derive(Default, Deserialize)]
struct Tags {
    #[serde(alias = "TITLE")]
    title: Option<String>,
    #[serde(alias = "ARTIST")]
    artist: Option<String>,
    #[serde(alias = "ALBUM")]
    album: Option<String>,
    #[serde(alias = "LANGUAGE")]
    language: Option<String>,
}

#[derive(Deserialize)]
struct Side {
    rotation: Option<f64>,
}

#[derive(Deserialize)]
struct Part {
    start_time: Option<String>,
    #[serde(default)]
    tags: Tags,
}

/// `None` if there is nothing that could be played.
pub(crate) fn read(told: &[u8]) -> Option<Film> {
    // Tags may be in any encoding, and are repeated as they are.
    let told = String::from_utf8_lossy(told);
    let told: Told = serde_json::from_str(&told).ok()?;
    let of_type = |name: &'static str| {
        let streams = told.streams.iter();
        streams.filter(move |stream| stream.codec_type.as_deref() == Some(name))
    };
    let mut seen = of_type("video").filter(|stream| stream.disposition.attached_pic == 0);
    let vision = seen.find_map(vision);
    let mut sounds: Vec<_> = of_type("audio").collect();
    // Keeps the order of the file, apart from the one that it wants to be played.
    sounds.sort_by_key(|stream| stream.disposition.default == 0);
    let sounds: Vec<_> = sounds.into_iter().map(sound).collect();
    if vision.is_none() && sounds.is_empty() {
        return None;
    }
    let of_streams = || {
        let times = told.streams.iter().map(|it| time(it.duration.as_deref()));
        times.max().flatten()
    };
    let mut covers = of_type("video").filter(|stream| stream.disposition.attached_pic != 0);
    let cover = covers.find_map(|stream| {
        Some(Cover {
            index: stream.index,
            size: Size::new(stream.width?, stream.height?)?,
        })
    });
    let subtitles = of_type("subtitle").filter_map(subtitle).collect();
    let duration = time(told.format.duration.as_deref()).or_else(of_streams);
    let format = told.format.names.unwrap_or_default();
    let tags = told.format.tags;
    Some(Film {
        chapters: chapters(told.chapters, duration),
        duration: duration.filter(|duration| !duration.is_zero()),
        vision,
        sounds,
        subtitles,
        cover,
        jumps_loosely: format.starts_with("mpeg"),
        knows_length: format.split(',').any(|name| EXACT.contains(&name)),
        title: worth(tags.title),
        artist: worth(tags.artist),
        album: worth(tags.album),
    })
}

fn sound(stream: &Stream) -> SoundTrack {
    SoundTrack {
        index: stream.index,
        codec: name(stream),
        // That is how files say that they do not know.
        language: worth(stream.tags.language.clone()).filter(|it| it != "und"),
        title: worth(stream.tags.title.clone()),
    }
}

/// `None` for formats that no `ffmpeg` can read, such as the teletext of the television.
fn subtitle(stream: &Stream) -> Option<SubtitleTrack> {
    let script = match stream.codec_name.as_deref()? {
        "subrip" | "srt" | "ass" | "ssa" | "webvtt" | "mov_text" | "text" | "microdvd"
        | "subviewer" | "sami" | "realtext" | "eia_608" => Script::Words,
        "hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "xsub" => Script::Pictures,
        _ => return None,
    };
    Some(SubtitleTrack {
        index: stream.index,
        script,
        language: worth(stream.tags.language.clone()).filter(|it| it != "und"),
        title: worth(stream.tags.title.clone()),
    })
}

fn vision(stream: &Stream) -> Option<Vision> {
    let stored = Size::new(stream.width?, stream.height?)?;
    let quarter = stream.side_data_list.iter().find_map(|side| side.rotation);
    let turned = match quarter {
        Some(turn) if (turn.abs() % 180.0 - 90.0).abs() < 45.0 => Turned::Upright,
        Some(_) | None => Turned::Lying,
    };
    Some(Vision {
        index: stream.index,
        size: shown(stored, stream.sample_aspect_ratio.as_deref(), turned),
        rate: rate(stream),
        codec: name(stream),
        colours: colours(stream, stored),
    })
}

fn colours(stream: &Stream, stored: Size) -> Colours {
    let is_told = !matches!(stream.color_space.as_deref(), None | Some("unknown"));
    match stream.color_transfer.as_deref() {
        Some("smpte2084") => Colours::Pq,
        Some("arib-std-b67") => Colours::Hlg,
        Some(_) | None if is_told || stored.height() < HIGH => Colours::AsTold,
        Some(_) | None => Colours::High,
    }
}

/// Wider or higher where the pixels are not square. It only ever grows, so nothing is lost.
fn shown(stored: Size, shape: Option<&str>, turned: Turned) -> Size {
    let (width, height) = (f64::from(stored.width()), f64::from(stored.height()));
    let shape = shape.and_then(|shape| fraction(shape, ':'));
    let shape = shape.map_or(1.0, |(across, down)| f64::from(across) / f64::from(down));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "larger ones are refused below"
    )]
    let (width, height) = if shape >= 1.0 {
        ((width * shape).round() as u32, stored.height())
    } else {
        (stored.width(), (height / shape).round() as u32)
    };
    let size = match turned {
        Turned::Lying => Size::new(width, height),
        Turned::Upright => Size::new(height, width),
    };
    size.unwrap_or(stored)
}

/// Pictures at uneven intervals get the rate that shows all of them, up to that of a screen.
fn rate(stream: &Stream) -> Rate {
    let read = |text: Option<&str>| {
        let (pictures, seconds) = fraction(text?, '/')?;
        Some(Rate { pictures, seconds })
    };
    let average = read(stream.avg_frame_rate.as_deref());
    let finest = read(stream.r_frame_rate.as_deref());
    let most = Rate::MOST.per_second();
    let fits = |rate: &Rate| rate.per_second() <= most && rate.per_second() >= 1.0;
    let per_second = |rate: &Rate| rate.per_second();
    match (average.filter(fits), finest.filter(fits)) {
        (Some(average), Some(finest)) if per_second(&finest) > per_second(&average) => finest,
        (Some(average), Some(_)) => average,
        (None, Some(finest)) => finest,
        // Too fine to be a rate, so the intervals are uneven.
        (Some(_) | None, None) => Rate::MOST,
    }
}

fn chapters(parts: Vec<Part>, duration: Option<Duration>) -> Vec<Chapter> {
    let chapter = |part: Part| {
        Some(Chapter {
            start: time(part.start_time.as_deref())?,
            title: worth(part.tags.title),
        })
    };
    let mut chapters: Vec<_> = parts.into_iter().filter_map(chapter).collect();
    chapters.sort_by_key(|chapter| chapter.start);
    chapters.dedup_by_key(|chapter| chapter.start);
    chapters.retain(|chapter| duration.is_none_or(|duration| chapter.start < duration));
    chapters.truncate(MOST_CHAPTERS);
    // A single one says no more than the name of the file.
    if chapters.len() < 2 {
        chapters.clear();
    }
    chapters
}

fn name(stream: &Stream) -> String {
    stream.codec_name.clone().unwrap_or_default()
}

fn worth(text: Option<String>) -> Option<String> {
    let text = text?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn time(text: Option<&str>) -> Option<Duration> {
    let seconds: f64 = text?.parse().ok()?;
    Duration::try_from_secs_f64(seconds).ok()
}

/// `None` unless both parts are more than nothing.
fn fraction(text: &str, sign: char) -> Option<(u32, u32)> {
    let (above, below) = text.split_once(sign)?;
    let (above, below) = (above.parse().ok()?, below.parse().ok()?);
    (above > 0 && below > 0).then_some((above, below))
}

#[cfg(test)]
mod tests;
