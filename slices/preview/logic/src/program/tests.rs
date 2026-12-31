//! Programs with an icon, and broken ones.

use std::io::Cursor;
use std::path::Path;

use backhand::{FilesystemWriter, NodeHeader};

use super::testing::*;
use crate::decode::decode;
use crate::picture::{Side, Unreadable};

/// The colour in the middle, and the size.
#[track_caller]
fn read(content: &[u8]) -> Result<([u8; 4], u32), Unreadable> {
    let decoded = decode(file(content), Side::new(64))?;
    let size = decoded.picture.size();
    let middle = ((size.height / 2 * size.width + size.width / 2) * 4) as usize;
    let [blue, green, red, alpha] = decoded.picture.pixels()[middle..middle + 4] else {
        unreachable!()
    };
    Ok(([red, green, blue, alpha], size.width))
}

fn app_image(files: &[(&str, &[u8])], links: &[(&str, &str)]) -> Vec<u8> {
    let mut squashfs = FilesystemWriter::default();
    let header = NodeHeader::new(0o755, 0, 0, 0);
    squashfs.push_dir("/usr", header).unwrap();
    for (path, content) in files {
        squashfs
            .push_file(Cursor::new(content.to_vec()), path, header)
            .unwrap();
    }
    for (path, target) in links {
        squashfs.push_symlink(target, path, header).unwrap();
    }
    let mut bytes = Cursor::new(Vec::new());
    squashfs.write(&mut bytes).unwrap();
    [elf(), bytes.into_inner()].concat()
}

#[test]
fn an_app_image_says_where_its_icon_is() {
    let (red, blue) = (picture(RED, 48), picture(BLUE, 48));
    let files: [(&str, &[u8]); 3] = [("/usr/a.png", &red), ("/b.png", &blue), ("/c.txt", b"1")];
    // From one link to the next, and not out of it.
    let links = [("/.DirIcon", "x"), ("/x", "../usr/./a.png")];
    assert_eq!(read(&app_image(&files, &links)), Ok((RED, 48)));
    // Without the first one, or with one that has no end.
    assert_eq!(read(&app_image(&files, &[])), Ok((BLUE, 48)));
    assert_eq!(
        read(&app_image(&files, &[("/.DirIcon", ".DirIcon")])),
        Ok((BLUE, 48))
    );
    assert_eq!(read(&app_image(&files[2..], &[])), Err(Unreadable::Unknown));
    assert_eq!(read(&elf()), Err(Unreadable::Unknown), "any program");
}

#[test]
fn a_program_for_windows_gives_its_largest_icon() {
    let (red, blue) = (picture(RED, 32), picture(BLUE, 48));
    // Zero stands for 256.
    assert_eq!(read(&exe(&[(32, &red), (0, &blue)])), Ok((BLUE, 48)));
    assert_eq!(read(&exe(&[(32, &red), (16, &blue)])), Ok((RED, 32)));

    // The older kind of picture: a head, 2 × 2 points from the bottom up, and a mask.
    let mut old = Vec::new();
    for number in [40_u32, 2, 4, 32 << 16 | 1, 0, 16, 0, 0, 0, 0] {
        old.extend(number.to_le_bytes());
    }
    old.extend([255, 0, 0, 255].repeat(4));
    old.extend([0; 8]);
    assert_eq!(read(&exe(&[(2, &old)])), Ok((BLUE, 2)));
    assert_eq!(read(b"MZ"), Err(Unreadable::Unknown));
    assert_eq!(read(&exe(&[])), Err(Unreadable::Broken));
}

#[test]
fn broken_programs_do_no_harm() {
    let red = picture(RED, 8);
    let image = app_image(&[("/.DirIcon", &red)], &[]);
    for good in [exe(&[(8, &red)]), image] {
        for length in (0..good.len()).step_by(7) {
            let _ = read(&good[..length]);
        }
        for place in 0..good.len() {
            let mut bad = good.clone();
            bad[place] = 0xff;
            // The helper would only end, but that costs time for the next file.
            let _ = std::panic::catch_unwind(|| read(&bad));
        }
    }
}

#[test]
fn only_names_of_programs_are_programs() {
    let named = |name: &str| {
        let path = std::env::temp_dir().join(Path::new(name));
        super::is_named_program(&onyx_core::AbsPath::parse(path).unwrap())
    };
    assert!(named("a.AppImage") && named("a.apk") && named("A.EXE") && !named("exe"));
}
