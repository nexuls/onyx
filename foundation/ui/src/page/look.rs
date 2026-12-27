//! The colours of a page: its text is quiet, and what stands out in it is bright.

use std::ops::Range;
use std::sync::Arc;

use crate::{ActiveStrata as _, ToHsla as _};
use gpui_kit::base::TextViewStyle;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::text::RangeHighlight;
use gpui_kit::{
    App, Global, HighlightStyle, Hsla, StyleRefinement, Styled as _, px, transparent_black,
};
use onyx_theme::Palette;

/// The style for the colours it was made from. The Kit lays a page out again whenever it
/// gets another one, so all pages share one until the theme changes.
struct Look(Arc<Palette>, TextViewStyle);

impl Global for Look {}

/// The style of a page in the colours of now.
#[must_use]
pub fn style(cx: &mut App) -> TextViewStyle {
    let palette = cx.strata().palette();
    if let Some(look) = cx.try_global::<Look>()
        && look.0 == palette
    {
        return look.1.clone();
    }
    let style = made_of(&palette, cx);
    cx.set_global(Look(palette, style.clone()));
    style
}

fn made_of(palette: &Palette, cx: &App) -> TextViewStyle {
    let theme = cx.theme();
    let (bright, quiet) = (palette.text.hsla(), palette.muted.hsla());
    let round = |style: StyleRefinement| style.rounded(theme.radius);
    TextViewStyle::default()
        .with_foreground(quiet)
        .with_muted_foreground(quiet)
        .with_heading(move |_| StyleRefinement::default().text_color(bright))
        .with_strong(HighlightStyle {
            color: Some(bright),
            ..HighlightStyle::default()
        })
        .with_inline_code(HighlightStyle {
            color: Some(bright),
            background_color: Some(theme.accent),
            ..HighlightStyle::default()
        })
        // Otherwise the box is as high as the capitals, and some fonts do not say how high
        // those are.
        .with_inline_code_style(StyleRefinement::default().py(px(1.0)))
        .with_table_head(
            StyleRefinement::default()
                .bg(theme.muted)
                .text_color(bright),
        )
        .with_link(theme.link)
        .with_link_hover(theme.link_hover)
        .with_selection(theme.selection)
        .with_code_background(theme.muted)
        .with_border(theme.border)
        .with_code_block(round(StyleRefinement::default()))
        .with_table(round(StyleRefinement::default()).bg(palette.sheet.hsla()))
        .with_table_row_hover(theme.table_hover)
        .with_dark(theme.is_dark())
}

/// Makes a stretch of the text bright. The style has no colour for words in italics.
#[must_use]
pub fn bright(range: Range<usize>, color: Hsla) -> RangeHighlight {
    RangeHighlight::new(range, transparent_black()).with_foreground(color)
}
