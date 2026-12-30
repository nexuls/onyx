//! How many files and lines a change is about, with the colours of what was added and
//! removed.

use std::ops::Range;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, HighlightStyle, Hsla, Role, SharedString, StyledText, div};
use onyx_git::{Changed, Counts, Extent};
use onyx_ui::tokens::Color;
use onyx_ui::tokens::{Edited, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::words;

/// The size of a whole change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Numbers {
    files: usize,
    lines: Counts,
}

impl Numbers {
    /// `None` if nothing has changed.
    pub(crate) fn of(changed: &[Changed]) -> Option<Self> {
        let lines = changed.iter().fold(Counts::default(), |sum, file| {
            let counts = match file.extent {
                Extent::Lines(counts) => counts,
                Extent::Folder | Extent::File => Counts::default(),
            };
            Counts {
                added: sum.added + counts.added,
                removed: sum.removed + counts.removed,
            }
        });
        let files = changed.len();
        (files > 0).then_some(Self { files, lines })
    }

    /// The same as git says it: `3 files changed, 54 insertions(+), 6 deletions(-)`.
    pub(crate) fn sentence(self, ground: Color, cx: &App) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let part = |count: usize, one: &str, sign: char, edited| {
            let color = palette.readable_on(palette.edited(edited), ground);
            let many = if count == 1 { "" } else { "s" };
            let words = format!("{count} {one}{many}({sign})");
            let words = div().text_color(color.hsla()).child(words);
            (count > 0).then(|| div().flex().child(", ").child(words))
        };
        let files = words::files(self.files);
        div()
            .id("sentence")
            .role(Role::Status)
            .aria_label(format!("{files}, {}", words::lines(self.lines)))
            .test_support()
            .flex()
            .flex_wrap()
            .child(format!("{files} changed"))
            .children(part(self.lines.added, "insertion", '+', Edited::Added))
            .children(part(self.lines.removed, "deletion", '-', Edited::Removed))
    }

    /// `ground` is what the numbers stand on.
    pub(crate) fn draw(self, ground: Color, cx: &App) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let number = |count: usize, sign: &str, edited| {
            let color = palette.readable_on(palette.edited(edited), ground);
            let number = div().text_color(color.hsla());
            (count > 0).then(|| number.child(format!("{sign}{count}")))
        };
        let files = words::files(self.files);
        div()
            .id("numbers")
            .role(Role::Status)
            .aria_label(format!("{files}, {}", words::lines(self.lines)))
            .test_support()
            .flex()
            .gap(space::SMALL)
            .child(files)
            .children(number(self.lines.added, "+", Edited::Added))
            .children(number(self.lines.removed, "−", Edited::Removed))
    }
}

/// The colour of what was added or removed, where it can be read on `ground`.
pub(crate) fn edited_on(ground: Color, edited: Edited, cx: &App) -> Hsla {
    let palette = cx.strata().palette();
    palette.readable_on(palette.edited(edited), ground).hsla()
}

/// A line of words in which counts such as `+120 −8` have their colours.
pub(crate) fn colored(words: SharedString, ground: Color, cx: &App) -> StyledText {
    let colors = counts(&words).into_iter().map(|(range, edited)| {
        let color = Some(edited_on(ground, edited, cx));
        let style = HighlightStyle {
            color,
            ..HighlightStyle::default()
        };
        (range, style)
    });
    let colors: Vec<_> = colors.collect();
    StyledText::new(words).with_highlights(colors)
}

/// Where the counts are. Nothing added or removed is nothing to point at.
fn counts(words: &str) -> Vec<(Range<usize>, Edited)> {
    let mut start = 0;
    let mut found = Vec::new();
    for word in words.split(' ') {
        let count = word.trim_end_matches(',');
        let signed = [('+', Edited::Added), ('−', Edited::Removed)];
        for (sign, edited) in signed {
            let number = count.strip_prefix(sign);
            if number.is_some_and(|number| number.starts_with(|first| matches!(first, '1'..='9'))) {
                found.push((start..start + count.len(), edited));
            }
        }
        start += word.len() + 1;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_found_between_words() {
        let words = "7 commits, +1,234 −56, 3 Jan";
        let found = counts(words).into_iter();
        let found: Vec<_> = found
            .map(|(range, edited)| (&words[range], edited))
            .collect();
        assert_eq!(found, [("+1,234", Edited::Added), ("−56", Edited::Removed)]);
        assert_eq!(counts("+0 −0, a − b + c"), []);
    }
}
