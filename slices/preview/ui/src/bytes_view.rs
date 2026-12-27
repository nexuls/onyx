//! [`BytesView`]: the bytes of a file as numbers, with the letters beside them (PRV-10).
//!
//! Only what is in sight is read, so a file may have any size.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::ops::Range;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Pixels, SharedString, Task, UniformListScrollHandle, Window, div, px, uniform_list,
};
use onyx_core::AbsPath;
use onyx_preview::{BytesPart, letter};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use crate::glance_view::sentence;

/// So much is read at once. A multiple of every length of a line.
const PART: u16 = 16 << 10;

/// Parts to keep. More than any screen shows.
const KEPT: usize = 32;

/// The first lines of a larger file. A list with more could not be scrolled finely.
const MOST: u64 = 16 << 20;

/// From this width on, a line has 16 bytes, and 8 below it.
const WIDE: Pixels = px(620.0);

pub(crate) struct BytesView {
    path: AbsPath,
    /// `None` until something was read.
    length: Option<u64>,
    failure: Option<SharedString>,
    parts: HashMap<u64, Part>,
    line: usize,
    scroll: UniformListScrollHandle,
}

enum Part {
    /// Dropping it gives it up.
    Coming {
        _reading: Task<()>,
    },
    Here(Vec<u8>),
}

impl BytesView {
    pub(crate) fn new(path: AbsPath, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            path,
            length: None,
            failure: None,
            parts: HashMap::new(),
            line: 8,
            scroll: UniformListScrollHandle::new(),
        };
        view.read(0, cx);
        view
    }

    pub(crate) const fn path(&self) -> &AbsPath {
        &self.path
    }

    /// Whether the first lines are there, or cannot be.
    pub(crate) const fn is_settled(&self) -> bool {
        self.length.is_some() || self.failure.is_some()
    }

    /// Lines get as long as there is room for.
    pub(crate) fn fit(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let line = if width >= WIDE { 16 } else { 8 };
        if self.line != line {
            self.line = line;
            cx.notify();
        }
    }

    fn read(&mut self, number: u64, cx: &mut Context<Self>) {
        if self.parts.contains_key(&number) {
            return;
        }
        if self.parts.len() >= KEPT {
            // Those that are far away. They are read again if somebody comes back.
            let near = KEPT as u64 / 4;
            self.parts.retain(|it, _| it.abs_diff(number) <= near);
        }
        let path = self.path.clone();
        let read =
            cx.background_spawn(
                async move { BytesPart::read(&path, number * u64::from(PART), PART) },
            );
        let reading = cx.spawn(async move |view, cx| {
            let found = read.await;
            let _ = view.update(cx, |view: &mut Self, cx| {
                match found {
                    Ok(part) => {
                        view.length = Some(part.length);
                        view.parts.insert(number, Part::Here(part.bytes));
                    }
                    Err(error) => {
                        view.failure = Some(sentence(&error.to_string()));
                    }
                }
                cx.notify();
            });
        });
        self.parts
            .insert(number, Part::Coming { _reading: reading });
    }

    /// The bytes of a line, as far as they are there.
    fn bytes(&self, line: usize) -> &[u8] {
        let start = line * self.line;
        let part = usize::from(PART);
        let Some(Part::Here(bytes)) = self.parts.get(&((start / part) as u64)) else {
            return &[];
        };
        let start = start % part;
        let end = (start + self.line).min(bytes.len());
        bytes.get(start..end).unwrap_or_default()
    }

    fn lines(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<gpui_kit::Div> {
        let part = usize::from(PART) / self.line;
        for number in range.start / part..=range.end.saturating_sub(1) / part {
            self.read(number as u64, cx);
        }
        let muted = cx.strata().palette().muted.hsla();
        let line = |line: usize| {
            let (numbers, letters) = words(self.bytes(line), self.line);
            div()
                .flex()
                .gap(space::MEDIUM)
                .child(
                    div()
                        .text_color(muted)
                        .child(format!("{:08x}", line * self.line)),
                )
                .child(numbers)
                .child(div().text_color(muted).child(letters))
        };
        range.map(line).collect()
    }
}

/// A line in numbers, always equally long, and in letters.
fn words(bytes: &[u8], line: usize) -> (String, String) {
    let mut numbers = String::with_capacity(line * 3 + 1);
    for at in 0..line {
        if at > 0 {
            numbers.push(' ');
        }
        if at > 0 && at % 8 == 0 {
            numbers.push(' ');
        }
        match bytes.get(at) {
            // Writing into a text cannot fail.
            Some(byte) => drop(write!(numbers, "{byte:02x}")),
            None => numbers.push_str("  "),
        }
    }
    (numbers, bytes.iter().copied().map(letter).collect())
}

impl Render for BytesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.strata().palette().muted.hsla();
        let length = self.length.unwrap_or_default();
        let count = length.min(MOST).div_ceil(self.line as u64);
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        let list = uniform_list(
            "bytes",
            count,
            cx.processor(|view, range, _, cx| view.lines(range, cx)),
        );
        let note = |words: SharedString| {
            let note = div().flex_none().text_size(text::SMALL);
            note.text_color(muted).child(words)
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(space::SMALL)
            .children(self.failure.clone().map(note))
            .when(length > MOST, |view| {
                view.child(note(
                    format!("The first {} MB are shown.", MOST >> 20).into(),
                ))
            })
            .child(
                list.track_scroll(&self.scroll)
                    .flex_1()
                    .min_h_0()
                    .whitespace_nowrap()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(text::SMALL),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_line_is_as_wide_as_a_full_one() {
        let (numbers, letters) = words(b"Onyx\0", 8);
        assert_eq!((&*numbers, &*letters), ("4f 6e 79 78 00         ", "Onyx."));
        assert_eq!(words(&[1; 16], 16).0.len(), words(&[], 16).0.len());
    }
}
