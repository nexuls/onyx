//! What a Markdown text points to: other files, places in the web, and its own headings.
//!
//! A text may come from anywhere, so nothing here opens anything. A [`Link`] or a
//! [`PictureSource`] only says what it would be, for the user to decide.

use std::ops::Range;

use onyx_core::AbsPath;
use percent_encoding::percent_decode_str;

const ENDINGS: [&str; 4] = ["md", "markdown", "mdown", "mkd"];

/// Whether a file is Markdown by its name. Nothing in the text tells.
#[must_use]
pub fn is_markdown(path: &AbsPath) -> bool {
    let ending = path.as_path().extension().and_then(|it| it.to_str());
    ending.is_some_and(|ending| {
        ENDINGS
            .iter()
            .any(|known| ending.eq_ignore_ascii_case(known))
    })
}

/// Where a link leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    /// To a heading of the same text, by the name that GitHub gives it.
    Heading(String),
    /// To a page in the web, or an address for mail.
    Web(String),
    /// To a file or folder, which may not exist.
    File(AbsPath),
}

impl Link {
    /// Reads the target of a link in this file. `None` for what no text should start, such
    /// as `javascript:` or the address of some app.
    #[must_use]
    pub fn parse(target: &str, file: &AbsPath) -> Option<Self> {
        if let Some(heading) = target.strip_prefix('#') {
            return Some(Self::Heading(decoded(heading)?));
        }
        match scheme(target) {
            Some("http" | "https" | "mailto") => Some(Self::Web(target.to_owned())),
            Some(_) => None,
            None => near(target, file).map(Self::File),
        }
    }
}

/// Where a picture comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureSource {
    /// From this computer, or a drive of it.
    File(AbsPath),
    /// From the web, where somebody learns that it was read.
    Web(String),
    /// From the text itself.
    Within(Vec<u8>),
}

impl PictureSource {
    /// Reads the address of a picture in this file.
    #[must_use]
    pub fn parse(address: &str, file: &AbsPath) -> Option<Self> {
        match scheme(address) {
            Some("http" | "https") => Some(Self::Web(address.to_owned())),
            Some("data") => {
                let (bytes, _) = data_url::DataUrl::process(address)
                    .ok()?
                    .decode_to_vec()
                    .ok()?;
                Some(Self::Within(bytes))
            }
            Some(_) => None,
            None => near(address, file).map(Self::File),
        }
    }
}

/// Finds the line of a heading by the name that GitHub gives it.
#[must_use]
pub fn find_heading(text: &str, name: &str) -> Option<Range<usize>> {
    let mut start = 0;
    let mut fence = None;
    for line in text.split_inclusive('\n') {
        let range = start..start + line.trim_end().len();
        start += line.len();
        let line = line.trim();
        let mark = ["```", "~~~"].into_iter().find(|it| line.starts_with(it));
        match (fence, mark) {
            (None, Some(mark)) => fence = Some(mark),
            (Some(open), Some(mark)) if open == mark => fence = None,
            (Some(_), _) => {}
            (None, None) => {
                let title = line.trim_start_matches('#');
                let level = line.len() - title.len();
                let is_heading = (1..=6).contains(&level) && title.starts_with(' ');
                if is_heading && name_of(title) == name.to_lowercase() {
                    return Some(range);
                }
            }
        }
    }
    None
}

/// Letters and digits stay, spaces become dashes, and the rest goes.
fn name_of(title: &str) -> String {
    let title = title.trim().trim_end_matches('#').trim_end().to_lowercase();
    let kept = title.chars().filter_map(|letter| match letter {
        ' ' => Some('-'),
        '-' | '_' => Some(letter),
        _ => letter.is_alphanumeric().then_some(letter),
    });
    kept.collect()
}

/// The part before the colon. A single letter is a drive of Windows.
fn scheme(address: &str) -> Option<&str> {
    let (scheme, _) = address.split_once(':')?;
    let fits = |letter: char| letter.is_ascii_alphanumeric() || "+-.".contains(letter);
    (scheme.len() > 1 && scheme.chars().all(fits)).then_some(scheme)
}

/// A path as seen from the folder of a file, without what only web servers understand.
fn near(address: &str, file: &AbsPath) -> Option<AbsPath> {
    // Two slashes would name another computer, in the web as in Windows.
    if address.starts_with("//") || address.starts_with("\\\\") {
        return None;
    }
    let path = address.split(['#', '?']).next()?;
    if path.is_empty() {
        return None;
    }
    let folder = file.parent()?;
    AbsPath::parse(folder.as_path().join(decoded(path)?)).ok()
}

fn decoded(text: &str) -> Option<String> {
    let text = percent_decode_str(text).decode_utf8().ok()?;
    Some(text.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(name: &str) -> AbsPath {
        AbsPath::parse(std::env::temp_dir().join(name)).unwrap()
    }

    #[test]
    fn links_lead_only_to_harmless_places() {
        let file = at("docs/a.md");
        let web = |url: &str| Some(Link::Web(url.into()));
        for (target, wanted) in [
            ("#My-Part", Some(Link::Heading("My-Part".into()))),
            ("https://a.example/b", web("https://a.example/b")),
            ("mailto:a@b.example", web("mailto:a@b.example")),
            ("../b%20c.md#part", Some(Link::File(at("b c.md")))),
            ("img/", Some(Link::File(at("docs/img")))),
            ("javascript:alert(1)", None),
            ("ssh://host", None),
            ("//host/share", None),
            ("\\\\host\\share", None),
            ("", None),
        ] {
            assert_eq!(Link::parse(target, &file), wanted, "{target}");
        }
    }

    #[test]
    fn pictures_come_from_files_the_web_or_the_text() {
        let file = at("docs/a.md");
        for (address, wanted) in [
            (
                "a.png?raw=true",
                Some(PictureSource::File(at("docs/a.png"))),
            ),
            (
                "http://a.example",
                Some(PictureSource::Web("http://a.example".into())),
            ),
            (
                "data:image/png;base64,YWI=",
                Some(PictureSource::Within(b"ab".to_vec())),
            ),
            ("file:///etc/a.png", None),
            ("//host/a.png", None),
        ] {
            assert_eq!(PictureSource::parse(address, &file), wanted, "{address}");
        }
    }

    #[test]
    fn headings_are_found_by_their_names() {
        let text = "# One\n```sh\n# Two\n```\n## Two & a half! ##\n#No\ntext\n";
        let found = |name| find_heading(text, name).map(|range| &text[range]);
        assert_eq!(found("one"), Some("# One"));
        assert_eq!(found("Two--a-half"), Some("## Two & a half! ##"));
        assert_eq!(found("two"), None);
        assert_eq!(found("no"), None);
    }

    #[test]
    fn only_names_tell_markdown() {
        assert!(is_markdown(&at("README.MD")));
        assert!(!is_markdown(&at("md")));
    }
}
