//! Apps made here, with each way to have an icon.

use super::super::testing::{BLUE, RED, file, picture, zip};
use super::*;

mod making;

use making::{Attribute as A, Resource, begin, end, manifest, table, xml};

const WHITE: u32 = 0xffff_ffff;

/// The colours in the middle and in the upper left corner.
#[track_caller]
fn read(content: &[u8]) -> Result<[[u8; 4]; 2], Unreadable> {
    let decoded = icon(file(content), Side::new(64))?;
    let width = decoded.picture.size().width as usize;
    let at = |place: usize| {
        let [blue, green, red, alpha] = decoded.picture.pixels()[place * 4..place * 4 + 4] else {
            unreachable!()
        };
        [red, green, blue, alpha]
    };
    Ok([at(width * width / 2 + width / 2), at(0)])
}

const ICON: u32 = 0x7f01_0000;
const COLOR: u32 = 0x7f02_0000;
const FRONT: u32 = 0x7f03_0000;
const DENSE: u16 = 640;

fn app(resources: &[Resource], files: &[(&str, &[u8])]) -> Vec<u8> {
    let (manifest, table) = (manifest(ICON), table(resources));
    let mut all: Vec<(&str, &[u8])> = vec![(MANIFEST, &manifest), ("resources.arsc", &table)];
    all.extend(files);
    zip(&all)
}

fn path(color: u32) -> Vec<Vec<u8>> {
    vec![
        begin(
            "vector",
            &[
                A::number("viewportWidth", 10.0),
                A::number("viewportHeight", 10.0),
            ],
        ),
        begin("group", &[A::number("translateX", 2.0)]),
        begin(
            "path",
            &[
                A::text("pathData", "M0,2h6v6h-6z"),
                A::color("fillColor", color),
            ],
        ),
        end("path"),
        end("group"),
        end("vector"),
    ]
}

fn layers() -> Vec<u8> {
    xml(&[
        begin("adaptive-icon", &[]),
        begin("background", &[A::reference("drawable", COLOR)]),
        end("background"),
        begin("foreground", &[A::reference("drawable", FRONT)]),
        end("foreground"),
        end("adaptive-icon"),
    ])
}

#[test]
fn the_sharpest_picture_is_taken() {
    let (red, blue) = (picture(RED, 48), picture(BLUE, 48));
    // Their names say nothing, as in many real ones.
    let resources = [
        Resource::text(ICON, 160, "res/a"),
        Resource::text(ICON, DENSE, "res/b"),
    ];
    let files: [(&str, &[u8]); 2] = [("res/a", &blue), ("res/b", &red)];
    assert_eq!(read(&app(&resources, &files)), Ok([RED; 2]));
    // One that is missing, or no picture, leaves the other.
    assert_eq!(read(&app(&resources, &files[..1])), Ok([BLUE; 2]));
    assert_eq!(read(&app(&resources, &[])), Err(Unreadable::Unknown));
}

#[test]
fn layers_are_put_together() {
    let resources = [
        Resource::text(ICON, table::ANY, "icon.xml"),
        Resource::color(COLOR, 0, 0xff00_00ff),
        Resource::text(FRONT, 0, "front.xml"),
    ];
    let (icon, front) = (layers(), xml(&path(0xffff_0000)));
    let files: [(&str, &[u8]); 2] = [("icon.xml", &icon), ("front.xml", &front)];
    // The corners are round.
    assert_eq!(read(&app(&resources, &files)), Ok([RED, [0; 4]]));
    // A layer may be a picture, and one that is missing leaves the other.
    let red = picture(RED, 8);
    let files: [(&str, &[u8]); 2] = [("icon.xml", &icon), ("front.xml", &red)];
    assert_eq!(read(&app(&resources, &files)).unwrap()[0], RED);
    assert_eq!(read(&app(&resources, &files[..1])).unwrap()[0], BLUE);
}

#[test]
fn drawings_can_have_gradients_and_be_inset() {
    let gradient = xml(&[
        begin(
            "gradient",
            &[
                A::number("endX", 10.0),
                A::color("startColor", 0xffff_0000),
                A::color("endColor", 0xffff_0000),
            ],
        ),
        end("gradient"),
    ]);
    let front = xml(&[
        begin("inset", &[A::number("insetLeft", 60.0)]),
        begin(
            "vector",
            &[
                A::number("viewportWidth", 1.0),
                A::number("viewportHeight", 1.0),
            ],
        ),
        begin(
            "path",
            &[
                A::text("pathData", "M0 0h1v1h-1z"),
                A::reference("fillColor", COLOR),
            ],
        ),
        end("path"),
        end("vector"),
        end("inset"),
    ]);
    let resources = [
        Resource::text(ICON, table::ANY, "front.xml"),
        Resource::text(COLOR, 0, "gradient.xml"),
    ];
    let files: [(&str, &[u8]); 2] = [("front.xml", &front), ("gradient.xml", &gradient)];
    let decoded = icon(file(&app(&resources, &files)), Side::new(108)).unwrap();
    let at = |x: usize| decoded.picture.pixels()[(54 * 108 + x) * 4..][..4].to_vec();
    assert_eq!((at(50), at(70)), (vec![0; 4], vec![0, 0, 255, 255]));
}

#[test]
fn a_path_cannot_bring_anything_else_along() {
    let evil = xml(&[
        begin(
            "vector",
            &[
                A::number("viewportWidth", 1.0),
                A::number("viewportHeight", 1.0),
            ],
        ),
        begin(
            "path",
            &[
                A::text("pathData", "M0 0\"/><image href=\"/etc/x"),
                A::color("fillColor", WHITE),
            ],
        ),
        end("path"),
        end("vector"),
    ]);
    let resources = [Resource::text(ICON, table::ANY, "a.xml")];
    let read = read(&app(&resources, &[("a.xml", &evil)]));
    assert_eq!(read, Ok([[0; 4]; 2]), "nothing is painted");
}

#[test]
fn files_that_name_each_other_have_an_end() {
    let circle = xml(&[
        begin("layer-list", &[]),
        begin("item", &[A::reference("drawable", ICON)]),
        end("item"),
        begin("item", &[A::reference("drawable", ICON)]),
        end("item"),
        end("layer-list"),
    ]);
    let resources = [
        Resource::text(ICON, table::ANY, "a.xml"),
        Resource::reference(ICON, 0, ICON),
    ];
    assert!(read(&app(&resources, &[("a.xml", &circle)])).is_err());
}

#[test]
fn a_bundle_has_a_picture_or_an_app() {
    let (red, blue) = (picture(RED, 48), picture(BLUE, 48));
    let resources = [Resource::text(ICON, DENSE, "a")];
    let base = app(&resources, &[("a", &red)]);
    let other = zip(&[("large", &[0; 5000])]);
    let files: [(&str, &[u8]); 3] = [
        ("split_config.en.apk", &other),
        ("base.apk", &base),
        ("icon.png", &blue),
    ];
    assert_eq!(read(&zip(&files)), Ok([BLUE; 2]));
    assert_eq!(read(&zip(&files[..2])), Ok([RED; 2]));
    assert_eq!(read(&zip(&files[..1])), Err(Unreadable::Broken));
    assert_eq!(read(&zip(&[("a.txt", b"1")])), Err(Unreadable::Unknown));
}

#[test]
fn broken_apps_do_no_harm() {
    let resources = [
        Resource::text(ICON, table::ANY, "icon.xml"),
        Resource::color(COLOR, 0, 0xff00_00ff),
        Resource::text(FRONT, 0, "front.xml"),
    ];
    let good = [
        manifest(ICON),
        table(&resources),
        layers(),
        xml(&path(WHITE)),
    ];
    for part in 0..good.len() {
        for place in 0..good[part].len() {
            for byte in [0, 0xff] {
                let mut bad = good.clone();
                bad[part][place] = byte;
                let [manifest, table, icon, front] = &bad;
                let _ = read(&zip(&[
                    (MANIFEST, manifest),
                    ("resources.arsc", table),
                    ("icon.xml", icon),
                    ("front.xml", front),
                ]));
            }
        }
    }
}
