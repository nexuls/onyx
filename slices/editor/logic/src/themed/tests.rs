//! Tests of pictures for light and dark themes, also in HTML that nobody would write.

use proptest::prelude::*;

use super::*;

const DARK: &str = "(prefers-color-scheme: dark)";

/// What stands for `a.png` on a dark and on a light ground.
fn offers(text: &str) -> (Option<String>, Option<String>) {
    let found = ThemedPictures::find(text);
    let on = |ground| found.instead_of("a.png", ground).map(str::to_owned);
    (on(Ground::Dark), on(Ground::Light))
}

#[test]
fn each_ground_has_its_picture() {
    let text = "# A\n<p>\n<picture>\n<source media=\"(prefers-color-scheme: dark)\" \
        srcset=\"d.png\">\n<source media=\"(prefers-color-scheme: light)\" srcset=\"l.png\">\n\
        <img src=\"a.png\" width=\"3\">\n</picture>\n</p>";
    assert_eq!(offers(text), (Some("d.png".into()), Some("l.png".into())));
}

#[test]
fn html_is_read_as_people_write_it() {
    for source in [
        format!("<source media='{DARK}' srcset='d.png'/>"),
        "<SOURCE\n  SrcSet = d.png\n  Media = \"( Prefers-Color-Scheme:DARK )\" >".to_owned(),
        format!("<source hidden media=\"{DARK}\" = srcset=\"d.png, d2.png 2x\">"),
        format!("<source media=\"{DARK}\" srcset=\"d.png 1x\" title=\"a > b\">"),
        format!("<!-- <img src=\"no.png\"> --><b><source media=\"{DARK}\" srcset=\"d.png\"></b>"),
        // The first that fits is taken.
        format!(
            "<source media=\"{DARK}\" srcset=\"d.png\"><source media=\"{DARK}\" srcset=\"e.png\">"
        ),
    ] {
        let text = format!("words <picture>{source}<img alt=\"\" src=\"a.png\"></picture>");
        assert_eq!(offers(&text), (Some("d.png".into()), None), "{source}");
    }
}

#[test]
fn addresses_are_written_as_the_kit_has_them() {
    let text = format!(
        "<picture><source media=\"{DARK}\" srcset=\"d?x=1&amp;y=2\"><img src=\"a?x&amp;y\"></picture>"
    );
    let found = ThemedPictures::find(&text);
    assert_eq!(found.instead_of("a?x&y", Ground::Dark), Some("d?x=1&y=2"));
}

#[test]
fn what_is_not_understood_leaves_the_image() {
    for text in [
        "<img src=\"a.png\">".to_owned(),
        "<picture><source srcset=\"d.avif\" type=\"image/avif\"><img src=\"a.png\"></picture>"
            .to_owned(),
        format!(
            "<picture><source media=\"{DARK} and (width > 9px)\" srcset=\"d.png\"><img src=\"a.png\">"
        ),
        format!("<picture><source media=\"{DARK}\" srcset=\" , \"><img src=\"a.png\"></picture>"),
        // The image has to be in the same picture.
        format!("<picture><source media=\"{DARK}\" srcset=\"d.png\"></picture><img src=\"a.png\">"),
        format!("<pictures><source media=\"{DARK}\" srcset=\"d.png\"><img src=\"a.png\">"),
        format!("<picture><source media=\"{DARK}\" srcset=\"d.png><img src=a.png>"),
    ] {
        assert_eq!(offers(&text), (None, None), "{text}");
    }
}

#[test]
fn pictures_that_never_end_are_read_once() {
    for part in ["<picture>", "<picture><!--", "<picture><source media=\""] {
        let began = std::time::Instant::now();
        assert_eq!(offers(&part.repeat(200_000)), (None, None));
        // Read again for each, this would take minutes.
        assert!(began.elapsed().as_secs() < 5, "{part}");
    }
}

proptest! {
    #[test]
    fn any_text_can_be_read(
        parts in proptest::collection::vec(
            prop_oneof![
                Just("<picture>"), Just("</picture"), Just("<source "), Just("<img "),
                Just("srcset="), Just("src="), Just("\""), Just("'"), Just(">"), Just("="),
                Just("<!--"), Just("-->"), Just("é"), Just(" "), Just("/"), Just("<"),
            ],
            0..40,
        )
    ) {
        let _ = ThemedPictures::find(&parts.concat());
    }
}
