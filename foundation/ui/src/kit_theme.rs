//! Translates a [`Palette`] into the theme format of GPUI Kit.
//!
//! The Kit derives any colour we leave out from the ones we give, so only the
//! colours that carry our look are listed. The values pass through JSON because
//! the Kit's theme types cannot be built directly from outside its crate.

use std::rc::Rc;

use gpui_kit::component::ThemeConfig;
use gpui_kit::{Pixels, SharedString};
use onyx_theme::Fonts;
use serde_json::{Map, Value, json};

use crate::tokens::{Appearance, Color, Palette, Vein, radius};

/// The Kit theme for a palette.
pub(crate) fn config(
    palette: &Palette,
    fonts: &Fonts,
    families: [SharedString; 2],
) -> Rc<ThemeConfig> {
    let config = serde_json::from_value(describe(palette, fonts, families));
    // Only the colour values differ between palettes, and all have one format.
    Rc::new(config.expect("a unit test parses both kinds of theme"))
}

fn describe(palette: &Palette, fonts: &Fonts, [words, letters]: [SharedString; 2]) -> Value {
    let mode = match palette.appearance {
        Appearance::Light => "light",
        Appearance::Dark => "dark",
    };
    json!({
        "name": "Onyx",
        "mode": mode,
        "font.family": words.as_ref(),
        "font.size": fonts.interface_size.get(),
        "mono_font.family": letters.as_ref(),
        "mono_font.size": fonts.code_size.get(),
        "radius": whole_pixels(radius::CONTROL),
        "radius.lg": whole_pixels(radius::PANEL),
        "colors": colors(palette),
        "highlight": code(palette),
    })
}

/// The Kit reads radii as whole numbers and refuses a decimal point.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "radii are small positive constants"
)]
fn whole_pixels(length: Pixels) -> u32 {
    f32::from(length).round() as u32
}

/// Every Kit colour that carries our look, by its name in Kit theme files.
fn colors(palette: &Palette) -> Value {
    let colors = [
        ("background", palette.sheet),
        ("foreground", palette.text),
        ("border", palette.hairline),
        ("input.border", palette.hairline),
        ("muted.background", palette.raised),
        ("muted.foreground", palette.muted),
        ("accent.background", palette.hover),
        ("accent.foreground", palette.text),
        ("secondary.background", palette.raised),
        ("secondary.foreground", palette.text),
        // Also a tool that is switched on, which has to differ from the rest.
        ("secondary.active.background", palette.hairline),
        ("primary.background", palette.accent),
        ("primary.foreground", palette.on_accent),
        ("ring", palette.accent),
        ("link", palette.accent),
        ("caret", palette.accent),
        ("selection.background", palette.selection),
        ("danger.background", palette.danger),
        ("danger.foreground", palette.base),
        ("warning.background", palette.vein(Vein::Amber)),
        ("info.background", palette.vein(Vein::Azure)),
        ("success.background", palette.accent),
        ("popover.background", palette.float),
        ("popover.foreground", palette.text),
        ("progress.bar.background", palette.accent),
        ("drag.border", palette.accent),
        ("drop_target.background", palette.selection),
        ("sidebar.background", palette.base),
        ("sidebar.foreground", palette.text),
        ("sidebar.border", palette.hairline),
        ("title_bar.background", palette.base),
        ("title_bar.border", palette.base),
        ("tab_bar.background", palette.base),
        ("tab.background", palette.base),
        ("tab.active.background", palette.sheet),
        ("status_bar.background", palette.base),
        ("status_bar.border", palette.hairline),
        ("list.background", palette.sheet),
        ("list.hover.background", palette.hover),
        ("list.active.background", palette.selection),
        ("list.active.border", palette.accent),
        ("table.background", palette.sheet),
        ("table.hover.background", palette.hover),
        ("table.active.background", palette.selection),
        ("table.active.border", palette.accent),
        ("table.head.background", palette.sheet),
        ("table.head.foreground", palette.muted),
        ("table.row.border", palette.sheet),
        ("window.border", palette.hairline),
    ];
    let colors = colors.map(|(name, color)| (name, color.to_css()));
    // Scrollbars lie on several surfaces, so only their handle has a colour.
    let clear = ("scrollbar.background", "#00000000".to_owned());
    let colors = colors.into_iter().chain([clear]);
    colors
        .map(|(name, color)| (name.to_owned(), Value::from(color)))
        .collect()
}

/// The colours of code. Few, so that each of them means something.
fn code(palette: &Palette) -> Value {
    let color = |color: Color| json!({ "color": color.to_css() });
    let ink = |vein| color(palette.ink(vein));
    let quiet = color(palette.muted);
    let plain = color(palette.text);
    let comment = json!({ "color": palette.muted.to_css(), "font_style": "italic" });
    let mut syntax = Map::new();
    let mut paint = |names: &[&str], style: &Value| {
        for name in names {
            syntax.insert((*name).to_owned(), style.clone());
        }
    };
    paint(&["comment", "comment_doc"], &comment);
    paint(&["operator", "punctuation", "punctuation.bracket"], &quiet);
    paint(&["punctuation.delimiter", "punctuation.special"], &quiet);
    paint(&["variable", "embedded", "emphasis"], &plain);
    paint(
        &["keyword", "preproc", "tag", "tag.doctype"],
        &ink(Vein::Orchid),
    );
    paint(&["string", "text.literal"], &ink(Vein::Jade));
    paint(
        &["number", "boolean", "constant", "string.escape"],
        &ink(Vein::Amber),
    );
    paint(
        &["string.regex", "string.special", "variable.special"],
        &ink(Vein::Amber),
    );
    paint(&["function", "constructor", "title"], &ink(Vein::Azure));
    paint(&["link_text", "link_uri", "label"], &ink(Vein::Azure));
    paint(
        &["type", "enum", "variant", "attribute", "property"],
        &ink(Vein::Coral),
    );
    json!({
        "editor.background": palette.sheet.to_css(),
        "editor.foreground": palette.text.to_css(),
        "editor.active_line.background": palette.hover.to_css(),
        "editor.line_number": palette.muted.to_css(),
        "editor.active_line_number": palette.text.to_css(),
        "syntax": syntax,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Kit ignores keys it does not know, so a typo would silently lose a
    /// colour. Writing the parsed theme back shows which keys it understood.
    #[test]
    fn the_kit_understands_every_key() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let palette = Palette::strata(appearance);
            let fonts = Fonts::default();
            let families = || ["Inter".into(), "Mono".into()];
            let ours = describe(palette, &fonts, families());
            let understood = serde_json::to_value(&*config(palette, &fonts, families())).unwrap();
            for key in ["font.family", "mono_font.family"] {
                assert_eq!(understood[key], ours[key], "{key}");
            }
            for key in ["font.size", "mono_font.size"] {
                assert_eq!(understood[key].as_f64(), ours[key].as_f64(), "{key}");
            }
            for (key, value) in ours["colors"].as_object().unwrap() {
                assert_eq!(&understood["colors"][key], value, "{key}");
            }
            assert_eq!(understood["mode"], ours["mode"]);
            for (key, value) in ours["highlight"]["syntax"].as_object().unwrap() {
                let style = &understood["highlight"]["syntax"][key];
                assert!(
                    style["color"].is_object() || style["color"].is_string(),
                    "{key}"
                );
                assert_eq!(style["font_style"], value["font_style"], "{key}");
            }
        }
    }
}
