//! [`Encoding`]: how the bytes of names in a zip become text.
//!
//! Zips say only whether a name is UTF-8. Older programs wrote whatever their computer used
//! and did not note which, so it has to be guessed, or chosen by the user.

use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};

/// With fewer bytes that are no plain letters, a guess is worth nothing. Tried with short
/// names in Japanese and German.
const ENOUGH: usize = 8;

/// A way to read names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Encoding(Option<&'static encoding_rs::Encoding>);

impl Encoding {
    /// That of the first PCs, which a zip has if it says nothing else.
    pub const DOS: Self = Self(None);

    const DOS_LABEL: &'static str = "IBM437";

    /// Those that people meet most often, with words for them.
    pub const COMMON: [(&'static str, &'static str); 10] = [
        ("UTF-8", "Unicode"),
        (Self::DOS_LABEL, "Western, DOS"),
        ("windows-1252", "Western, Windows"),
        ("windows-1250", "Central European"),
        ("IBM866", "Cyrillic, DOS"),
        ("windows-1251", "Cyrillic, Windows"),
        ("Shift_JIS", "Japanese"),
        ("GBK", "Chinese, simplified"),
        ("Big5", "Chinese, traditional"),
        ("EUC-KR", "Korean"),
    ];

    /// Finds one by a name such as `Shift_JIS`.
    #[must_use]
    pub fn parse(label: &str) -> Option<Self> {
        if label.eq_ignore_ascii_case(Self::DOS_LABEL) {
            return Some(Self::DOS);
        }
        let found = encoding_rs::Encoding::for_label(label.as_bytes())?;
        Some(Self(Some(found)))
    }

    /// Its usual name.
    #[must_use]
    pub fn label(self) -> &'static str {
        self.0.map_or(Self::DOS_LABEL, encoding_rs::Encoding::name)
    }

    /// The likeliest one for names that belong together. `None` if all are UTF-8.
    pub(crate) fn guess<'a>(names: impl Iterator<Item = &'a [u8]> + Clone) -> Option<Self> {
        if names.clone().all(|name| str::from_utf8(name).is_ok()) {
            return None;
        }
        let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
        let mut strange = 0;
        for name in names {
            strange += name.iter().filter(|byte| !byte.is_ascii()).count();
            detector.feed(name, false);
            detector.feed(b"\n", false);
        }
        detector.feed(b"", true);
        if strange < ENOUGH {
            return Some(Self::DOS);
        }
        Some(Self(Some(detector.guess(None, Utf8Detection::Deny))))
    }

    /// The text, or `None` for [`Self::DOS`], which the reader of zips knows itself.
    pub(crate) fn decode(self, name: &[u8]) -> Option<String> {
        let (text, _) = self.0?.decode_without_bom_handling(name);
        Some(text.into_owned())
    }
}

#[cfg(test)]
mod tests {
    use encoding_rs::{GBK, IBM866, SHIFT_JIS};

    use super::*;

    #[test]
    fn those_in_the_menu_exist() {
        for (label, words) in Encoding::COMMON {
            let found = Encoding::parse(label).map(Encoding::label);
            assert_eq!(found, Some(label), "{words}");
        }
    }

    #[test]
    fn names_together_give_a_good_guess() {
        for (encoding, names) in [
            (SHIFT_JIS, ["写真/東京タワー.jpg", "書類/請求書_2019.pdf"]),
            (GBK, ["照片/北京.jpg", "文件/合同.doc"]),
            (IBM866, ["Документы/договор.doc", "Фото/лето.jpg"]),
        ] {
            let raw = names.map(|name| encoding.encode(name).0.into_owned());
            let guess = Encoding::guess(raw.iter().map(Vec::as_slice)).unwrap();
            assert_eq!(guess.label(), encoding.name());
            assert_eq!(guess.decode(&raw[0]).as_deref(), Some(names[0]));
        }
    }

    #[test]
    fn without_enough_to_go_by_it_is_what_zips_say() {
        let german = [&b"Gr\x94\xe1e.txt"[..]];
        assert_eq!(Encoding::guess(german.into_iter()), Some(Encoding::DOS));
        let modern = ["Größe".as_bytes(), b"a"];
        assert_eq!(Encoding::guess(modern.into_iter()), None);
    }

    #[test]
    fn every_label_leads_back() {
        for label in ["IBM437", "Shift_JIS", "windows-1252", "UTF-8"] {
            assert_eq!(Encoding::parse(label).unwrap().label(), label);
        }
        assert_eq!(Encoding::parse("nonsense"), None);
    }
}
