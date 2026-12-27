//! Texts with values between commas, or between another sign that has to be found out.

use std::fs::File;
use std::io::{self, Read as _};

use csv::{ReaderBuilder, StringRecord};
use onyx_core::AbsPath;

use super::sheet::{Filling, Refused, Room, Sheet};
use crate::beginning::{decode, is_text};

/// What stands between two values.
#[derive(Clone, Copy)]
pub(super) enum Sign {
    Always(u8),
    /// Each program and country has another one.
    FindOut,
}

/// The endings, and what they promise.
const ENDINGS: [(&str, Sign); 4] = [
    ("csv", Sign::FindOut),
    ("tsv", Sign::Always(b'\t')),
    ("tab", Sign::Always(b'\t')),
    ("psv", Sign::Always(b'|')),
];

/// Of two that fit equally well, the rarer one in ordinary texts is meant.
const SIGNS: [u8; 4] = *b"\t;|,";

/// More of a text is not read.
const MOST: u64 = 64 << 20;

/// So many rows tell the sign.
const TRIED: usize = 100;

/// Whether it is such a text. `start` are its first bytes. An empty one is better written to
/// than looked at.
pub(crate) fn is_separated(path: &AbsPath, start: &[u8]) -> bool {
    ending(path).is_some() && is_text(start) && !decode(start).trim().is_empty()
}

fn ending(path: &AbsPath) -> Option<Sign> {
    let ending = path.as_path().extension()?;
    let known = |(name, sign): &(&str, _)| ending.eq_ignore_ascii_case(name).then_some(*sign);
    ENDINGS.iter().find_map(known)
}

pub(super) fn read(path: &AbsPath, file: File) -> io::Result<Sheet> {
    let mut bytes = Vec::new();
    file.take(MOST + 1).read_to_end(&mut bytes)?;
    let is_cut = bytes.len() as u64 > MOST;
    let text = decode(&bytes);
    drop(bytes);
    let mut sheet = parse(&text, ending(path).unwrap_or(Sign::FindOut));
    sheet.is_cut |= is_cut;
    Ok(sheet)
}

pub(super) fn parse(text: &str, sign: Sign) -> Sheet {
    // Excel writes the sign into the first line, if it was told to.
    let told = text.strip_prefix("sep=").and_then(|rest| {
        let (sign, rest) = (*rest.as_bytes().first()?, rest.get(1..)?);
        let rest = rest.strip_prefix('\r').unwrap_or(rest).strip_prefix('\n')?;
        Some((sign, rest))
    });
    let (sign, text) = match (told, sign) {
        (Some((sign, rest)), _) => (sign, rest),
        (None, Sign::Always(sign)) => (sign, text),
        (None, Sign::FindOut) => (guess(text), text),
    };
    let mut room = Room::default();
    let mut filling = Filling::new("", &mut room);
    for (row, record) in records(text, sign).enumerate() {
        for (column, value) in record.iter().enumerate() {
            match filling.put(row, column, value) {
                Ok(()) => {}
                Err(Refused::Full | Refused::Disorder) => return filling.done(),
            }
        }
    }
    filling.done()
}

/// The sign that cuts most rows into equally many values.
fn guess(text: &str) -> u8 {
    let score = |sign: &u8| {
        let lengths: Vec<_> = records(text, *sign)
            .take(TRIED)
            .map(|it| it.len())
            .collect();
        let same = |length: usize| lengths.iter().filter(|it| **it == length).count();
        let more = lengths.iter().filter(|length| **length > 1);
        more.map(|length| same(*length)).max().unwrap_or(0)
    };
    let best = SIGNS.iter().rev().max_by_key(|sign| score(sign));
    best.copied().filter(|sign| score(sign) > 0).unwrap_or(b',')
}

fn records(text: &str, sign: u8) -> impl Iterator<Item = StringRecord> {
    let reader = ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(sign)
        .from_reader(io::Cursor::new(text.as_bytes()));
    // It accepts everything that is made of letters, and the memory cannot fail.
    let mut reader = reader;
    let mut record = StringRecord::new();
    std::iter::from_fn(move || {
        let is_there = reader.read_record(&mut record).ok()?;
        is_there.then(|| record.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<Vec<String>> {
        let sheet = parse(text, Sign::FindOut);
        let row = |row| sheet.row(row).map(str::to_owned).collect();
        (0..sheet.rows()).map(row).collect()
    }

    #[test]
    fn the_sign_is_found_out() {
        for text in [
            "a,b\n1,2\n",
            "a;b\r\n1;2\r\n",
            "a\tb\n1\t2",
            "a|b\n1|2",
            "sep=#\r\na#b\r\n1#2",
            "\n\na,b\n\n1,2\n",
        ] {
            assert_eq!(rows(text), [["a", "b"], ["1", "2"]], "{text:?}");
        }
        // Many countries write numbers so.
        assert_eq!(rows("1,5;2,5\n3,0;4,1"), [["1,5", "2,5"], ["3,0", "4,1"]]);
        assert_eq!(rows("one\ntwo"), [["one"], ["two"]]);
    }

    #[test]
    fn values_may_have_signs_and_lines_in_them() {
        let text = "name,note\n\"A, B\",\"two\nlines \"\"here\"\"\"\nlong,1,2,3\nshort";
        let found = rows(text);
        assert_eq!(found[1], ["A, B", "two\nlines \"here\""]);
        assert_eq!((found[2].len(), found[3].len()), (4, 1));
    }

    #[test]
    fn only_texts_with_the_right_name_are_tables() {
        let is_one = |name: &str, start: &[u8]| {
            let path = AbsPath::parse(std::env::temp_dir().join(name)).unwrap();
            is_separated(&path, start)
        };
        assert!(is_one("a.CSV", b"a,b"));
        assert!(is_one("a.tsv", b"\xff\xfea\0\t\0"));
        assert!(!is_one("a.txt", b"a,b"));
        assert!(!is_one("a.csv", b"a\0b"));
        assert!(!is_one("a.csv", b" \n"));
    }
}
