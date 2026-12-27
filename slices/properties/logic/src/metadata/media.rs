//! Music and films: what they are called, and how long they play.

use std::fs::File;
use std::io::BufReader;
use std::time::Duration;

use lofty::config::ParseOptions;
use lofty::file::{AudioFile as _, TaggedFile, TaggedFileExt as _};
use lofty::probe::Probe;
use lofty::tag::Accessor;
use nom_exif::{MediaParser, MediaSource, TrackInfo, TrackInfoTag};

use super::{Detail, again, line, picture};

pub(super) fn audio(file: &File) -> Vec<Detail> {
    // A cover can be many megabytes, and nobody looks at it here.
    let options = ParseOptions::new().read_cover_art(false);
    let probe = Probe::new(BufReader::new(file)).options(options);
    let known = probe.guess_file_type().ok();
    match known.and_then(|probe| probe.read().ok()) {
        Some(song) => tags(&song).chain(sound(&song)).collect(),
        // Matroska holds sound as well, and only the other library knows it.
        None => video(file),
    }
}

fn tags(file: &TaggedFile) -> impl Iterator<Item = Detail> {
    let tag = file.primary_tag().or_else(|| file.first_tag());
    let words = |text: Option<std::borrow::Cow<'_, str>>| line(&text?);
    [
        tag.and_then(|tag| words(tag.title())).map(Detail::Title),
        tag.and_then(|tag| words(tag.artist())).map(Detail::Artist),
        tag.and_then(|tag| words(tag.album())).map(Detail::Album),
        tag.and_then(Accessor::track).map(Detail::Track),
        tag.and_then(Accessor::date)
            .map(|date| Detail::Year(date.year)),
        tag.and_then(|tag| words(tag.genre())).map(Detail::Genre),
    ]
    .into_iter()
    .flatten()
}

fn sound(file: &TaggedFile) -> impl Iterator<Item = Detail> {
    let sound = file.properties();
    let above = |number: Option<u32>| number.filter(|number| *number > 0);
    let bits = above(sound.audio_bitrate()).or_else(|| above(sound.overall_bitrate()));
    let channels = sound.channels().filter(|channels| *channels > 0);
    [
        length(sound.duration()),
        bits.map(Detail::BitRate),
        above(sound.sample_rate()).map(Detail::SampleRate),
        channels.map(Detail::Channels),
    ]
    .into_iter()
    .flatten()
}

pub(super) fn video(file: &File) -> Vec<Detail> {
    let source = again(file).ok().map(MediaSource::seekable);
    let track = source.and_then(|source| MediaParser::new().parse_track(source.ok()?).ok());
    let Some(track) = track else {
        return Vec::new();
    };
    let words = |tag| line(track.get(tag)?.as_str()?);
    let playing = track.get(TrackInfoTag::DurationMs);
    let playing = playing.and_then(nom_exif::EntryValue::as_u64);
    let camera = picture::camera(words(TrackInfoTag::Make), words(TrackInfoTag::Model));
    [
        dimensions(&track),
        playing.and_then(|time| length(Duration::from_millis(time))),
        made(&track),
        camera.map(Detail::Camera),
        track.gps_info().and_then(picture::place),
        words(TrackInfoTag::Author).map(Detail::Author),
        words(TrackInfoTag::Software).map(Detail::Program),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn dimensions(track: &TrackInfo) -> Option<Detail> {
    let side = |tag| u64::try_from(track.get(tag)?.try_as_integer()?).ok();
    let (width, height) = (side(TrackInfoTag::Width)?, side(TrackInfoTag::Height)?);
    (width > 0 && height > 0).then_some(Detail::Dimensions { width, height })
}

fn made(track: &TrackInfo) -> Option<Detail> {
    let date = track
        .get(TrackInfoTag::CreateDate)?
        .as_datetime()?
        .aware()?;
    let seconds = u64::try_from(date.timestamp()).ok()?;
    // Programs that do not know the date write zero, which means 1904 or 1970.
    let since_1970 = (seconds > 0).then(|| Duration::from_secs(seconds))?;
    Some(Detail::Made(std::time::UNIX_EPOCH + since_1970))
}

/// Live recordings and broken files say zero.
fn length(playing: Duration) -> Option<Detail> {
    (!playing.is_zero()).then_some(Detail::Length(playing))
}
