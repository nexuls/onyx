//! How wide the columns are, and how much of a value has room in a cell.

use gpui_kit::{Pixels, SharedString, px};
use onyx_preview::Sheet;

/// Rows that decide how wide the columns are at first.
const LOOKED_AT: usize = 300;

/// More of a value is only seen below the table.
pub(super) const LETTERS: usize = 300;

pub(super) const NARROWEST: Pixels = px(56.0);
const WIDEST: Pixels = px(320.0);

/// Lines have one height, so only the beginning of a value fits.
pub(super) fn first_line(value: &str) -> SharedString {
    let line = value.trim_start().lines().next().unwrap_or_default();
    match line.char_indices().nth(LETTERS) {
        Some((end, _)) => format!("{}…", &line[..end]).into(),
        None if line.len() < value.trim().len() => format!("{line} …").into(),
        None => line.to_owned().into(),
    }
}

pub(super) fn widths(sheet: &Sheet) -> Vec<Pixels> {
    let mut longest = vec![0; sheet.columns()];
    for row in 0..sheet.rows().min(LOOKED_AT) {
        for (longest, value) in longest.iter_mut().zip(sheet.row(row)) {
            *longest = length(value).max(*longest);
        }
    }
    let width = |letters| width(letters).clamp(NARROWEST, WIDEST);
    longest.into_iter().map(width).collect()
}

pub(super) fn length(value: &str) -> usize {
    let line = value.lines().next().unwrap_or_default();
    line.chars().take(LETTERS).count()
}

/// Nearly right for ordinary words and numbers. Measuring thousands of them would take too
/// long.
pub(super) fn width(letters: usize) -> Pixels {
    #[allow(clippy::cast_precision_loss, reason = "there are only a few hundred")]
    let letters = letters as f32;
    px(letters * 7.5 + 22.0)
}
