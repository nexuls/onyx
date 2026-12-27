//! Tests with small files that are put together here, byte by byte.

use std::fmt::Write as _;
use std::io::Write as _;

use onyx_core::{AbsPath, NonEmpty};
use onyx_platform::apps::NoApps;
use onyx_testkit::Tree;

use super::*;

/// Writes a file, and tells what is found in it.
fn found(name: &str, bytes: &[u8]) -> Vec<Detail> {
    let tree = Tree::new(&[]);
    let mut file = std::fs::File::create_new(tree.at(name)).unwrap();
    file.write_all(bytes).unwrap();
    let path = AbsPath::parse(tree.at(name)).unwrap();
    let facts = Facts::read(&NonEmpty::one(path.clone()), &NoApps).unwrap();
    let file = File::open(path.as_path()).unwrap();
    let found = read(&file, facts.content().unwrap());
    // What reaches the app has gone this way.
    let told = wire::parse(&wire::text(&found)).unwrap();
    assert_eq!(told, found);
    told
}

/// A table of EXIF in the order of small machines: numbers of 16 bits, and texts.
fn exif(orientation: u16, texts: &[(u16, &str)]) -> Vec<u8> {
    let count = 1 + texts.len();
    let mut table = b"II*\0\x08\0\0\0".to_vec();
    table.extend(u16::try_from(count).unwrap().to_le_bytes());
    let mut rest = Vec::new();
    let rest_begins = 8 + 2 + 12 * count + 4;
    let mut entries: Vec<(u16, Vec<u8>)> = texts
        .iter()
        .map(|(tag, text)| {
            let mut entry = 2_u16.to_le_bytes().to_vec();
            entry.extend(u32::try_from(text.len() + 1).unwrap().to_le_bytes());
            let place = rest_begins + rest.len();
            entry.extend(u32::try_from(place).unwrap().to_le_bytes());
            rest.extend(text.bytes().chain([0]));
            (*tag, entry)
        })
        .collect();
    let mut turn = vec![3, 0, 1, 0, 0, 0];
    turn.extend(u32::from(orientation).to_le_bytes());
    entries.push((0x0112, turn));
    entries.sort();
    for (tag, entry) in entries {
        table.extend(tag.to_le_bytes());
        table.extend(entry);
    }
    table.extend([0; 4]);
    table.extend(rest);
    table
}

fn jpeg(width: u16, height: u16, exif: &[u8]) -> Vec<u8> {
    let mut file = vec![0xFF, 0xD8, 0xFF, 0xE1];
    file.extend(u16::try_from(exif.len() + 8).unwrap().to_be_bytes());
    file.extend(b"Exif\0\0");
    file.extend(exif);
    file.extend([0xFF, 0xC0, 0, 11, 8]);
    file.extend(height.to_be_bytes());
    file.extend(width.to_be_bytes());
    file.extend([1, 1, 0x11, 0]);
    file.extend([0xFF, 0xDA, 0, 8, 1, 1, 0, 0, 63, 0]);
    // The library wants to see some of the picture before it believes in one.
    file.extend([0; 512]);
    file.extend([0xFF, 0xD9]);
    file
}

#[test]
fn a_photo_is_as_large_as_it_is_shown() {
    let texts = [(0x010F, "Onyx"), (0x0110, "Camera One"), (0x013B, " A\nB ")];
    let photo = found("photo.jpg", &jpeg(40, 30, &exif(6, &texts)));
    let expected = [
        Detail::Dimensions {
            width: 30,
            height: 40,
        },
        Detail::Camera("Onyx Camera One".into()),
        Detail::Author("A B".into()),
    ];
    assert_eq!(photo, expected);
    let lying = found("photo.jpg", &jpeg(40, 30, &exif(1, &[])));
    let expected = Detail::Dimensions {
        width: 40,
        height: 30,
    };
    assert_eq!(lying, [expected]);
}

#[test]
fn a_maker_is_not_named_twice() {
    let camera = |maker: &str, model: &str| picture::camera(line(maker), line(model));
    let name = camera("Canon", "Canon EOS R5");
    assert_eq!(name.as_deref(), Some("Canon EOS R5"));
    let name = camera("NIKON CORPORATION", "NIKON Z 6");
    assert_eq!(name.as_deref(), Some("NIKON Z 6"));
    assert_eq!(camera("", "Pixel").as_deref(), Some("Pixel"));
    assert_eq!(camera("", ""), None);
}

/// Sound without compression: 8000 measures a second, two channels, 8 bits.
fn wav(seconds: u32, title: &str) -> Vec<u8> {
    let chunk = |name: &[u8; 4], content: &[u8]| {
        let mut chunk = name.to_vec();
        chunk.extend(u32::try_from(content.len()).unwrap().to_le_bytes());
        chunk.extend(content);
        chunk.extend(vec![0; content.len() % 2]);
        chunk
    };
    let mut format = vec![1, 0, 2, 0];
    format.extend(8000_u32.to_le_bytes());
    format.extend(16_000_u32.to_le_bytes());
    format.extend([2, 0, 8, 0]);
    let name = [title.as_bytes(), &[0]].concat();
    let content = [
        b"WAVE".to_vec(),
        chunk(b"fmt ", &format),
        chunk(b"LIST", &[b"INFO".to_vec(), chunk(b"INAM", &name)].concat()),
        chunk(b"data", &vec![128; 16_000 * seconds as usize]),
    ];
    chunk(b"RIFF", &content.concat())
}

#[test]
fn a_song_tells_its_name_and_length() {
    let song = found("song.wav", &wav(3, "Night"));
    let expected = [
        Detail::Title("Night".into()),
        Detail::Length(Duration::from_secs(3)),
        Detail::BitRate(128),
        Detail::SampleRate(8000),
        Detail::Channels(2),
    ];
    assert_eq!(song, expected);
}

/// A film without any pictures in it, which still says how large they would be.
fn mp4() -> Vec<u8> {
    let part = |name: &[u8; 4], content: &[u8]| {
        let mut part = u32::try_from(content.len() + 8)
            .unwrap()
            .to_be_bytes()
            .to_vec();
        part.extend(name);
        part.extend(content);
        part
    };
    // Dates, a thousand steps a second, 65 seconds.
    let mut head = vec![0; 12];
    // The first of January 2020, counted from 1904.
    head[4..8].copy_from_slice(&3_660_681_600_u32.to_be_bytes());
    head.extend(1000_u32.to_be_bytes());
    head.extend(65_000_u32.to_be_bytes());
    head.extend([0, 1, 0, 0, 1, 0]);
    head.resize(100, 0);
    let mut track = vec![0, 0, 0, 7];
    track.extend([0; 72]);
    track.extend((640_u32 << 16).to_be_bytes());
    track.extend((360_u32 << 16).to_be_bytes());
    let pictures = part(
        b"mdia",
        &part(b"hdlr", b"\0\0\0\0\0\0\0\0vide\0\0\0\0\0\0\0\0\0\0\0\0\0"),
    );
    let track = [part(b"tkhd", &track), pictures].concat();
    let film = [part(b"mvhd", &head), part(b"trak", &track)];
    [
        part(b"ftyp", b"isom\0\0\x02\0isomiso2"),
        part(b"moov", &film.concat()),
        part(b"mdat", &[0; 64]),
    ]
    .concat()
}

#[test]
fn a_film_tells_its_size_and_length() {
    let film = found("film.mp4", &mp4());
    let made = std::time::UNIX_EPOCH + Duration::from_hours(438_288);
    let expected = [
        Detail::Dimensions {
            width: 640,
            height: 360,
        },
        Detail::Length(Duration::from_secs(65)),
        Detail::Made(made),
    ];
    assert_eq!(film, expected);
}

/// A document with as many empty pages.
fn pages(count: usize) -> Vec<u8> {
    let mut objects = vec![
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        {
            let all: Vec<_> = (0..count).map(|page| format!("{} 0 R", page + 4)).collect();
            format!("<</Type/Pages/Count {count}/Kids[{}]>>", all.join(" "))
        },
        "<</Title(On stones)/Author(A. Uthor)>>".to_owned(),
    ];
    objects.resize(
        count + 3,
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 9 9]>>".into(),
    );
    let mut file = "%PDF-1.4\n".to_owned();
    let mut places = String::new();
    for (index, object) in objects.iter().enumerate() {
        writeln!(places, "{:010} 00000 n ", file.len()).unwrap();
        write!(file, "{} 0 obj\n{object}\nendobj\n", index + 1).unwrap();
    }
    let (table, size) = (file.len(), objects.len() + 1);
    write!(file, "xref\n0 {size}\n0000000000 65535 f \n{places}").unwrap();
    write!(file, "trailer\n<</Size {size}/Root 1 0 R/Info 3 0 R>>\n").unwrap();
    write!(file, "startxref\n{table}\n%%EOF\n").unwrap();
    file.into_bytes()
}

#[test]
fn a_document_tells_its_pages() {
    let expected = [
        Detail::Title("On stones".into()),
        Detail::Author("A. Uthor".into()),
        Detail::Pages(3),
    ];
    assert_eq!(found("stones.pdf", &pages(3)), expected);
}

#[test]
fn a_text_is_counted() {
    let expected = [Detail::Lines(2), Detail::Words(3), Detail::Letters(14)];
    assert_eq!(found("a.rs", "grüne Äpfel\nja".as_bytes()), expected);
    assert_eq!(found("a.rs", b"\xFF\xFE"), []);
}

#[test]
fn a_file_that_lies_about_its_content_says_nothing() {
    for name in ["a.jpg", "a.mp3", "a.mp4", "a.pdf"] {
        for bytes in [&b""[..], b"nothing of the kind", &[0xFF; 64]] {
            assert_eq!(found(name, bytes), [], "{name}");
        }
    }
    // Cut off anywhere, a file must not stop the program.
    for (name, whole) in [
        ("a.jpg", jpeg(4, 3, &exif(6, &[(0x010F, "Onyx")]))),
        ("a.mp4", mp4()),
        ("a.pdf", pages(1)),
    ] {
        for end in (0..whole.len()).step_by(7) {
            found(name, &whole[..end]);
        }
    }
}

#[test]
fn a_text_fits_on_a_line() {
    assert_eq!(line(" a\r\n\tb\0"), Some("a b".into()));
    assert_eq!(line(" \n"), None);
    let long = line(&"ä".repeat(LONGEST + 1)).unwrap();
    assert_eq!(long.chars().count(), LONGEST + 1);
    assert!(long.ends_with('…'));
}
