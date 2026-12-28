//! [`Settings`]: how texts are shown and saved, and its JSON form.

use onyx_fs::{Field, Json};

use crate::Indent;

/// When a text is saved without being asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Autosave {
    /// Never.
    #[default]
    Off,
    /// Soon after the last key.
    AfterPause,
    /// When the keys go somewhere else, such as another tab or another window.
    OnLeaving,
}

onyx_fs::words!(Autosave {
    Autosave::Off => "off",
    Autosave::AfterPause => "pause",
    Autosave::OnLeaving => "leaving",
});

/// How a Markdown file opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkdownSide {
    /// As it is meant to be read.
    #[default]
    Page,
    /// As it is written.
    Source,
}

onyx_fs::words!(MarkdownSide {
    MarkdownSide::Page => "page",
    MarkdownSide::Source => "source",
});

/// Whether the pictures of a page may come from the web, which tells the server that
/// somebody reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WebPictures {
    /// Once for each file.
    #[default]
    Ask,
    /// Without a question.
    Always,
    /// Not at all.
    Never,
}

onyx_fs::words!(WebPictures {
    WebPictures::Ask => "ask",
    WebPictures::Always => "always",
    WebPictures::Never => "never",
});

/// `"tab"`, or the number of spaces.
impl Field for Indent {
    fn read(json: &Json) -> Option<Self> {
        if json.as_str() == Some("tab") {
            return Some(Self::Tab);
        }
        let count = usize::try_from(json.as_u64()?).ok()?;
        (1..=8).contains(&count).then_some(Self::Spaces(count))
    }

    fn write(&self) -> Json {
        match self {
            Self::Tab => "tab".into(),
            Self::Spaces(count) => (*count).into(),
        }
    }
}

onyx_fs::stored! {
    /// The choices of the user about texts.
    pub struct Settings in "editor.json", "The settings of the editor" {
        /// Whether long lines are broken.
        wraps: bool = true, "wrap";
        /// Whether lines have numbers.
        line_numbers: bool = true, "line numbers";
        /// Whether code has colours.
        colors: bool = true, "colors";
        /// What lines begin with where a file gives no hint.
        indent: Indent = Indent::USUAL, "indent";
        /// Whether saving takes away spaces at the ends of lines.
        trims: bool = false, "trim";
        /// Whether saving ends the last line.
        ends_last_line: bool = false, "end last line";
        /// When a text is saved without being asked.
        autosave: Autosave = Autosave::Off, "autosave";
        /// How Markdown opens.
        markdown: MarkdownSide = MarkdownSide::Page, "markdown";
        /// Whether a page may load pictures from the web.
        web_pictures: WebPictures = WebPictures::Ask, "web pictures";
    }
}

#[cfg(test)]
mod tests {
    use onyx_fs::Stored as _;

    use super::*;

    #[test]
    fn choices_come_back() {
        for indent in [Indent::Tab, Indent::Spaces(1), Indent::Spaces(8)] {
            let settings = Settings {
                indent,
                autosave: Autosave::OnLeaving,
                ..Settings::default()
            };
            assert_eq!(Settings::parse(&settings.to_text()), (settings, true));
        }
        let (settings, understood) = Settings::parse(r#"{"version": 1, "indent": 0}"#);
        assert_eq!((settings, understood), (Settings::default(), false));
    }
}
