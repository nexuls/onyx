//! Tests for reading GTK colours, with excerpts shaped like real themes.

use proptest::prelude::*;

use super::*;

#[test]
fn an_adwaita_style_theme_is_read() {
    let colors = parse(
        "@define-color blue_3 #3584e4;
         @define-color accent_bg_color @blue_3;
         @define-color error_bg_color #c01c28;
         @define-color error_color mix(@error_bg_color,white,0.5);
         @define-color window_bg_color #222226;
         @define-color view_bg_color #1d1d20;
         @define-color view_fg_color white;",
    )
    .unwrap();
    assert_eq!(colors.window, Color::hex(0x22_2226));
    assert_eq!(colors.view, Color::hex(0x1D_1D20));
    assert_eq!(colors.text, Color::WHITE);
    assert_eq!(colors.accent, Some(Color::hex(0x35_84E4)));
    assert_eq!(colors.danger, Some(Color::hex(0xE0_8E94)));
}

#[test]
fn css_variables_are_read_without_the_other_variant() {
    let colors = parse(
        ":root { --window-bg-color: #fafafb; --view-bg-color: var(--window-bg-color);
                 --window-fg-color: rgb(0 0 6 / 80%); }
         @media (prefers-color-scheme: dark) { :root { --window-bg-color: #222226; } }",
    )
    .unwrap();
    assert_eq!(colors.view, Color::hex(0xFA_FAFB));
    assert_eq!(colors.text, Color::rgb(0, 0, 6));
}

#[test]
fn a_gtk_3_theme_uses_the_older_names() {
    let colors = parse(
        "@define-color theme_bg_color #eeeeee; @define-color theme_base_color shade(#808080, 1.5);
         @define-color theme_text_color alpha(black, 0.8);",
    )
    .unwrap();
    assert_eq!(colors.window, Color::hex(0xEE_EEEE));
    assert_eq!(colors.view, Color::hex(0xC0_C0C0));
    assert_eq!(colors.text, Color::BLACK);
}

#[test]
fn the_users_own_sheet_wins() {
    let css = "@define-color window_bg_color #111; @define-color fg_color #eee;";
    let user = "@define-color window_bg_color #222;";
    assert_eq!(
        parse(&format!("{css}{user}")).unwrap().window,
        Color::hex(0x22_2222)
    );
}

#[test]
fn circular_references_end() {
    let css = "@define-color window_bg_color @a; @define-color a mix(@a,@window_bg_color,0.5);";
    assert_eq!(parse(css), None);
}

proptest! {
    #[test]
    fn arbitrary_text_never_panics(css in "[@a-z_(),#0-9;{}/* .:日-]{0,80}") {
        let _ = parse(&css);
        let _ = parse(&format!("@define-color window_bg_color {css};"));
    }
}
