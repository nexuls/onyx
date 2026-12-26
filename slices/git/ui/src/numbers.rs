//! How many files and lines a change is about, with the colours of what was added and
//! removed.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Role, div};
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
