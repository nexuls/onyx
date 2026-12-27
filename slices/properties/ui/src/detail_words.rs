//! What a file says about its content, in words.

use std::time::Duration;

use jiff::ZonedDateTime;
use onyx_properties::{Content, Detail};
use onyx_ui::moment_in_full;

pub(crate) use crate::words::grouped;

/// What the content is.
pub(crate) const fn content(content: Content) -> &'static str {
    match content {
        Content::Picture => "Picture",
        Content::Audio => "Sound",
        Content::Video => "Video",
        Content::Pdf => "Document",
        Content::Text => "Text",
    }
}

/// What it is, and the value.
pub(crate) fn detail(detail: &Detail, now: &ZonedDateTime) -> (&'static str, String) {
    match detail {
        Detail::Title(text) => ("Title", text.clone()),
        Detail::Artist(text) => ("Artist", text.clone()),
        Detail::Author(text) => ("Author", text.clone()),
        Detail::Album(text) => ("Album", text.clone()),
        Detail::Track(number) => ("Track", number.to_string()),
        Detail::Year(year) => ("Year", year.to_string()),
        Detail::Genre(text) => ("Genre", text.clone()),
        Detail::Description(text) => ("Description", text.clone()),
        Detail::Copyright(text) => ("Copyright", text.clone()),
        Detail::Dimensions { width, height } => ("Dimensions", dimensions(*width, *height)),
        Detail::Length(playing) => ("Length", length(*playing)),
        Detail::BitRate(number) => ("Bit rate", format!("{} kbit/s", grouped((*number).into()))),
        Detail::SampleRate(number) => ("Sample rate", format!("{} Hz", grouped((*number).into()))),
        Detail::Channels(number) => ("Channels", channels(*number)),
        Detail::Taken(date) => {
            // The same words as for the other dates, without a zone.
            let words = date.strftime("%B %-d, %Y at %-I:%M %p");
            ("Taken", words.to_string())
        }
        Detail::Made(date) => ("Made", moment_in_full(*date, now)),
        Detail::Camera(text) => ("Camera", text.clone()),
        Detail::Lens(text) => ("Lens", text.clone()),
        Detail::Aperture(number) => ("Aperture", format!("f/{}", short(*number))),
        Detail::Exposure(seconds) => ("Exposure", exposure(*seconds)),
        Detail::Sensitivity(number) => ("Sensitivity", format!("ISO {number}")),
        Detail::FocalLength(number) => ("Focal length", format!("{} mm", short(*number))),
        Detail::Place {
            latitude,
            longitude,
        } => ("Place", place(*latitude, *longitude)),
        Detail::Program(text) => ("Made with", text.clone()),
        Detail::Pages(number) => ("Pages", grouped((*number).into())),
        Detail::Lines(number) => ("Lines", grouped(*number)),
        Detail::Words(number) => ("Words", grouped(*number)),
        Detail::Letters(number) => ("Characters", grouped(*number)),
    }
}

/// `4000 × 3000 (12.0 megapixels)`.
fn dimensions(width: u64, height: u64) -> String {
    let size = format!("{width} × {height}");
    let tenths = width.saturating_mul(height).saturating_add(50_000) / 100_000;
    if tenths < 10 {
        return size;
    }
    format!("{size} ({}.{} megapixels)", tenths / 10, tenths % 10)
}

/// `3:05`, or `1:02:03` with hours.
fn length(playing: Duration) -> String {
    // What is shorter than a second would be 0:00.
    let seconds = playing.as_millis().saturating_add(500) / 1000;
    let seconds = seconds.max(1);
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn channels(number: u8) -> String {
    match number {
        1 => "1 (mono)".into(),
        2 => "2 (stereo)".into(),
        _ => number.to_string(),
    }
}

/// With one digit after the point, if there is something to say with it.
fn short(number: f64) -> String {
    let text = format!("{number:.1}");
    text.strip_suffix(".0")
        .map(ToOwned::to_owned)
        .unwrap_or(text)
}

/// `1/250 s`, as it is written on cameras.
fn exposure(seconds: f64) -> String {
    if seconds < 0.4 {
        format!("1/{:.0} s", 1.0 / seconds)
    } else {
        format!("{} s", short(seconds))
    }
}

/// `52.5200° N, 13.4050° E`, which maps understand.
fn place(latitude: f64, longitude: f64) -> String {
    let north = if latitude < 0.0 { "S" } else { "N" };
    let east = if longitude < 0.0 { "W" } else { "E" };
    let (latitude, longitude) = (latitude.abs(), longitude.abs());
    format!("{latitude:.4}° {north}, {longitude:.4}° {east}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_on_cameras() {
        assert_eq!(dimensions(4000, 3000), "4000 × 3000 (12.0 megapixels)");
        assert_eq!(dimensions(64, 64), "64 × 64");
        assert_eq!((short(1.8), short(50.0)), ("1.8".into(), "50".into()));
        let times = [0.004, 0.25, 0.5, 30.0].map(exposure);
        assert_eq!(times, ["1/250 s", "1/4 s", "0.5 s", "30 s"]);
        assert_eq!(place(-33.8568, 151.2153), "33.8568° S, 151.2153° E");
    }

    #[test]
    fn a_length_looks_like_a_clock() {
        let words = |milliseconds| length(Duration::from_millis(milliseconds));
        assert_eq!(words(200), "0:01");
        assert_eq!(words(185_400), "3:05");
        assert_eq!(words(3_723_000), "1:02:03");
    }

    #[test]
    fn a_photo_keeps_the_hour_of_its_camera() {
        let taken = Detail::Taken("2026-10-24T22:14:25".parse().unwrap());
        let words = detail(&taken, &ZonedDateTime::now());
        assert_eq!(words, ("Taken", "October 24, 2026 at 10:14 PM".into()));
    }
}
