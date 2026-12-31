//! Small programs with an icon, made here for the tests.
#![allow(clippy::cast_possible_truncation, reason = "everything is small here")]

use std::fs::File;
use std::io::{Cursor, Seek as _, Write as _};

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

pub(super) const RED: [u8; 4] = [255, 0, 0, 255];
pub(super) const BLUE: [u8; 4] = [0, 0, 255, 255];

pub(super) fn file(content: &[u8]) -> File {
    let tree = onyx_testkit::Tree::new(&["file"]);
    let mut options = std::fs::OpenOptions::new();
    let mut file = options
        .read(true)
        .write(true)
        .open(tree.at("file"))
        .unwrap();
    file.write_all(content).unwrap();
    file.rewind().unwrap();
    file
}

/// One colour in a square.
pub(super) fn picture(color: [u8; 4], side: u32) -> Vec<u8> {
    let image = RgbaImage::from_pixel(side, side, Rgba(color));
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::from(image)
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

pub(super) fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, content) in files {
        zip.start_file(*name, options).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The head of a program for Linux with nothing in it.
pub(super) fn elf() -> Vec<u8> {
    let mut head = vec![0; 64];
    head[..6].copy_from_slice(b"\x7fELF\x02\x01");
    head[0x28] = 64;
    head
}

/// A program for Windows with this picture as its icon, which is said to be so wide.
pub(super) fn exe(icons: &[(u8, &[u8])]) -> Vec<u8> {
    const ADDRESS: u32 = 0x1000;
    const FOLDER: u32 = 1 << 31;
    let folder = |entries: &[(u32, u32)]| {
        let mut bytes = vec![0; 14];
        bytes.extend((entries.len() as u16).to_le_bytes());
        for (number, to) in entries {
            bytes.extend(number.to_le_bytes());
            bytes.extend(to.to_le_bytes());
        }
        bytes
    };
    let mut list = vec![0, 0, 1, 0, icons.len() as u8, 0];
    for (place, (width, content)) in icons.iter().enumerate() {
        list.extend([*width, *width, 0, 0, 1, 0, 32, 0]);
        list.extend((content.len() as u32).to_le_bytes());
        list.extend((place as u16 + 1).to_le_bytes());
    }
    // Two kinds, the numbers of each, a folder with a language for each, and the places.
    let count = icons.len() as u32;
    let (pictures, lists) = (32, 32 + 16 + 8 * count);
    let languages = lists + 24;
    let places = languages + 24 * (count + 1);
    let contents = places + 16 * (count + 1);
    let mut resources = folder(&[(3, pictures | FOLDER), (14, lists | FOLDER)]);
    let numbers = (0..count).map(|it| (it + 1, (languages + 24 * it) | FOLDER));
    resources.extend(folder(&numbers.collect::<Vec<_>>()));
    resources.extend(folder(&[(1, (languages + 24 * count) | FOLDER)]));
    for it in 0..=count {
        resources.extend(folder(&[(1033, places + 16 * it)]));
    }
    let parts = icons.iter().map(|(_, content)| *content).chain([&*list]);
    let mut at = ADDRESS + contents;
    for part in parts.clone() {
        for number in [at, part.len() as u32, 0, 0] {
            resources.extend(number.to_le_bytes());
        }
        at += part.len() as u32;
    }
    parts.for_each(|part| resources.extend(part));

    let mut file = vec![0; 0x40];
    file[..2].copy_from_slice(b"MZ");
    file[0x3c] = 0x40;
    file.extend(b"PE\0\0\x64\x86\x01\0");
    file.extend([0; 12]);
    file.extend([240, 0, 0, 0]);
    let mut options = vec![0; 240];
    options[..2].copy_from_slice(&0x20b_u16.to_le_bytes());
    options[128..132].copy_from_slice(&ADDRESS.to_le_bytes());
    file.extend(options);
    let size = resources.len() as u32;
    let begin = file.len() as u32 + 40;
    file.extend(b".rsrc\0\0\0");
    for number in [size, ADDRESS, size, begin, 0, 0, 0, 0] {
        file.extend(number.to_le_bytes());
    }
    file.extend(resources);
    file
}
