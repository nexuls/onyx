//! How files are written on a clipboard of Linux.
//!
//! There is a common form that lists files, `text/uri-list`, but it cannot say
//! that they were cut. GNOME and KDE each added their own answer, so we offer
//! both and understand both.

use std::fmt::Write as _;

use onyx_core::{AbsPath, NonEmpty, percent_decode, percent_encode};

use super::{FileClip, Intent};

pub(super) const URIS: &str = "text/uri-list";
pub(super) const GNOME: &str = "x-special/gnome-copied-files";
pub(super) const KDE: &str = "application/x-kde-cutselection";
/// For a terminal or a text editor.
pub(super) const TEXT: &str = "text/plain;charset=utf-8";

fn uri(path: &AbsPath) -> String {
    format!("file://{}", percent_encode(path.as_path()))
}

pub(super) fn uris(clip: &FileClip) -> String {
    clip.items.iter().fold(String::new(), |mut text, path| {
        // Writing to a string cannot fail.
        let _ = write!(text, "{}\r\n", uri(path));
        text
    })
}

pub(super) fn gnome(clip: &FileClip) -> String {
    let intent = match clip.intent {
        Intent::Copy => "copy",
        Intent::Move => "cut",
    };
    let lines = std::iter::once(intent.to_owned()).chain(clip.items.iter().map(uri));
    lines.collect::<Vec<_>>().join("\n")
}

pub(super) fn kde(clip: &FileClip) -> String {
    match clip.intent {
        Intent::Copy => "0".into(),
        Intent::Move => "1".into(),
    }
}

pub(super) fn text(clip: &FileClip) -> String {
    let paths = clip
        .items
        .iter()
        .map(|path| path.as_path().to_string_lossy());
    paths.collect::<Vec<_>>().join("\n")
}

pub(super) fn parse_gnome(text: &str) -> Option<FileClip> {
    let (intent, files) = text.split_once('\n')?;
    let intent = match intent.trim_end() {
        "copy" => Intent::Copy,
        "cut" => Intent::Move,
        _ => return None,
    };
    let items = paths(files)?;
    Some(FileClip { intent, items })
}

pub(super) fn parse_uris(text: &str, kde: Option<&str>) -> Option<FileClip> {
    let cut = kde.is_some_and(|flag| flag.trim_end_matches('\0').trim() == "1");
    let intent = if cut { Intent::Move } else { Intent::Copy };
    let items = paths(text)?;
    Some(FileClip { intent, items })
}

/// All of them or none: pasting only a part would look like success.
fn paths(text: &str) -> Option<NonEmpty<AbsPath>> {
    let lines = text.lines().map(str::trim_end);
    let lines = lines.filter(|line| !line.is_empty() && !line.starts_with('#'));
    let paths: Option<Vec<_>> = lines.map(parse_uri).collect();
    NonEmpty::from_items(paths?)
}

/// Only files of this computer have a path.
fn parse_uri(uri: &str) -> Option<AbsPath> {
    let rest = uri.strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    AbsPath::parse(percent_decode(path)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(intent: Intent) -> FileClip {
        let paths = ["/home/a b/ä.txt", "/tmp/new\nline"];
        let paths = paths.map(|path| AbsPath::parse(path).unwrap());
        FileClip {
            intent,
            items: NonEmpty::from_items(paths).unwrap(),
        }
    }

    #[test]
    fn both_forms_survive_a_round_trip() {
        for intent in [Intent::Copy, Intent::Move] {
            let clip = clip(intent);
            assert_eq!(parse_gnome(&gnome(&clip)), Some(clip.clone()));
            assert_eq!(parse_uris(&uris(&clip), Some(&kde(&clip))), Some(clip));
        }
    }

    #[test]
    fn a_list_without_an_intent_is_a_copy() {
        let clip = parse_uris("# from a browser\r\nfile://localhost/a\r\n", None).unwrap();
        assert_eq!(clip.intent, Intent::Copy);
        assert_eq!(clip.items.first().as_path().to_str(), Some("/a"));
    }

    #[test]
    fn files_elsewhere_refuse_the_whole_list() {
        for text in [
            "sftp://host/a",
            "file://host/a",
            "",
            "copy\n",
            "file:///a\nhttp://b",
        ] {
            assert_eq!(parse_uris(text, None), None, "{text}");
        }
        assert_eq!(parse_gnome("link\nfile:///a"), None);
    }
}
