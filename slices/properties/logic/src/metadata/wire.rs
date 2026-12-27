//! How a request and its answer look between the app and the helper.
//!
//! The app does not trust the answer: a hostile file may have taken over the helper. So
//! every value is parsed as if it came from the file itself.

use std::time::{Duration, UNIX_EPOCH};

use serde_json::{Value, json};

use super::{Content, Detail, line};

/// No file says as many things. More would only fill the page.
const MOST: usize = 64;

pub(super) const fn request(content: Content) -> [u8; 1] {
    [match content {
        Content::Picture => 0,
        Content::Audio => 1,
        Content::Video => 2,
        Content::Pdf => 3,
        Content::Text => 4,
    }]
}

pub(super) fn parse_request(bytes: &[u8]) -> Option<Content> {
    Some(match bytes {
        [0] => Content::Picture,
        [1] => Content::Audio,
        [2] => Content::Video,
        [3] => Content::Pdf,
        [4] => Content::Text,
        _ => return None,
    })
}

pub(super) fn text(details: &[Detail]) -> Vec<u8> {
    let all: Vec<_> = details.iter().map(value).collect();
    Value::from(all).to_string().into_bytes()
}

/// `None` if a single value is not what the helper would say.
pub(super) fn parse(text: &[u8]) -> Option<Vec<Detail>> {
    let all: Vec<Value> = serde_json::from_slice(text).ok()?;
    (all.len() <= MOST).then_some(())?;
    all.iter().map(parse_value).collect()
}

fn value(detail: &Detail) -> Value {
    match detail {
        Detail::Title(text) => json!(["title", text]),
        Detail::Artist(text) => json!(["artist", text]),
        Detail::Author(text) => json!(["author", text]),
        Detail::Album(text) => json!(["album", text]),
        Detail::Track(number) => json!(["track", number]),
        Detail::Year(year) => json!(["year", year]),
        Detail::Genre(text) => json!(["genre", text]),
        Detail::Description(text) => json!(["description", text]),
        Detail::Copyright(text) => json!(["copyright", text]),
        Detail::Dimensions { width, height } => json!(["dimensions", width, height]),
        Detail::Length(playing) => {
            json!(["length", playing.as_secs(), playing.subsec_nanos()])
        }
        Detail::BitRate(number) => json!(["bits", number]),
        Detail::SampleRate(number) => json!(["samples", number]),
        Detail::Channels(number) => json!(["channels", number]),
        Detail::Taken(date) => json!(["taken", date.to_string()]),
        Detail::Made(date) => {
            // What is older has no date by then, see `media::made`.
            let since = date.duration_since(UNIX_EPOCH).unwrap_or_default();
            json!(["made", since.as_secs()])
        }
        Detail::Camera(text) => json!(["camera", text]),
        Detail::Lens(text) => json!(["lens", text]),
        Detail::Aperture(number) => json!(["aperture", number]),
        Detail::Exposure(number) => json!(["exposure", number]),
        Detail::Sensitivity(number) => json!(["sensitivity", number]),
        Detail::FocalLength(number) => json!(["focal length", number]),
        Detail::Place {
            latitude,
            longitude,
        } => json!(["place", latitude, longitude]),
        Detail::Program(text) => json!(["program", text]),
        Detail::Pages(number) => json!(["pages", number]),
        Detail::Lines(number) => json!(["lines", number]),
        Detail::Words(number) => json!(["words", number]),
        Detail::Letters(number) => json!(["letters", number]),
    }
}

fn parse_value(value: &Value) -> Option<Detail> {
    let (name, values) = value.as_array()?.split_first()?;
    let words = || line(values.first()?.as_str()?);
    let whole = |at: usize| values.get(at)?.as_u64();
    let small = || u32::try_from(whole(0)?).ok();
    let number = |at: usize| values.get(at)?.as_f64().filter(|it| it.is_finite());
    let above_zero = || number(0).filter(|number| *number > 0.0);
    Some(match name.as_str()? {
        "title" => Detail::Title(words()?),
        "artist" => Detail::Artist(words()?),
        "author" => Detail::Author(words()?),
        "album" => Detail::Album(words()?),
        "track" => Detail::Track(small()?),
        "year" => Detail::Year(small()?.try_into().ok()?),
        "genre" => Detail::Genre(words()?),
        "description" => Detail::Description(words()?),
        "copyright" => Detail::Copyright(words()?),
        "dimensions" => Detail::Dimensions {
            width: whole(0)?,
            height: whole(1)?,
        },
        "length" => {
            let nanos = u32::try_from(whole(1)?).ok()?;
            let nanos = (nanos < 1_000_000_000).then_some(nanos)?;
            Detail::Length(Duration::new(whole(0)?, nanos))
        }
        "bits" => Detail::BitRate(small()?),
        "samples" => Detail::SampleRate(small()?),
        "channels" => Detail::Channels(small()?.try_into().ok()?),
        "taken" => Detail::Taken(values.first()?.as_str()?.parse().ok()?),
        "made" => Detail::Made(UNIX_EPOCH.checked_add(Duration::from_secs(whole(0)?))?),
        "camera" => Detail::Camera(words()?),
        "lens" => Detail::Lens(words()?),
        "aperture" => Detail::Aperture(above_zero()?),
        "exposure" => Detail::Exposure(above_zero()?),
        "sensitivity" => Detail::Sensitivity(small()?),
        "focal length" => Detail::FocalLength(above_zero()?),
        "place" => Detail::Place {
            latitude: number(0)?,
            longitude: number(1)?,
        },
        "program" => Detail::Program(words()?),
        "pages" => Detail::Pages(small()?),
        "lines" => Detail::Lines(whole(0)?),
        "words" => Detail::Words(whole(0)?),
        "letters" => Detail::Letters(whole(0)?),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_can_be_said_arrives() {
        let word = || "a – b".to_owned();
        let details = [
            Detail::Title(word()),
            Detail::Artist(word()),
            Detail::Author(word()),
            Detail::Album(word()),
            Detail::Track(3),
            Detail::Year(1999),
            Detail::Genre(word()),
            Detail::Description(word()),
            Detail::Copyright(word()),
            Detail::Dimensions {
                width: 40,
                height: u64::MAX,
            },
            Detail::Length(Duration::from_millis(1234)),
            Detail::BitRate(128),
            Detail::SampleRate(44_100),
            Detail::Channels(2),
            Detail::Taken("2026-10-24T22:14:25".parse().unwrap()),
            Detail::Made(UNIX_EPOCH + Duration::from_secs(9)),
            Detail::Camera(word()),
            Detail::Lens(word()),
            Detail::Aperture(1.8),
            Detail::Exposure(0.004),
            Detail::Sensitivity(100),
            Detail::FocalLength(35.5),
            Detail::Place {
                latitude: -33.8568,
                longitude: 151.2153,
            },
            Detail::Program(word()),
            Detail::Pages(7),
            Detail::Lines(1),
            Detail::Words(2),
            Detail::Letters(3),
        ];
        assert_eq!(parse(&text(&details)).as_deref(), Some(&details[..]));
    }

    #[test]
    fn a_helper_that_was_taken_over_cannot_fool_the_app() {
        for bad in [
            "",
            "{}",
            "[1]",
            r#"[["title"]]"#,
            r#"[["title", "\n"]]"#,
            r#"[["secret", "a"]]"#,
            r#"[["year", 70000]]"#,
            r#"[["exposure", 0]]"#,
            r#"[["length", 1, 1000000000]]"#,
            r#"[["made", 18446744073709551615]]"#,
        ] {
            assert_eq!(parse(bad.as_bytes()), None, "{bad}");
        }
        let long = format!(r#"[["title", "{}"]]"#, "a".repeat(5000));
        let long = parse(long.as_bytes()).unwrap();
        assert!(matches!(&long[..], [Detail::Title(text)] if text.len() < 400));
        let many = vec![r#"["pages", 1]"#; MOST + 1].join(",");
        assert_eq!(parse(format!("[{many}]").as_bytes()), None);
    }
}
