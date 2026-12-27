//! Names of languages. Files write only two or three letters.

/// Those that films have most, with the letters used for them.
const NAMES: [(&str, &[&str]); 36] = [
    ("Arabic", &["ar", "ara"]),
    ("Bengali", &["bn", "ben"]),
    ("Bulgarian", &["bg", "bul"]),
    ("Chinese", &["zh", "zho", "chi"]),
    ("Croatian", &["hr", "hrv"]),
    ("Czech", &["cs", "ces", "cze"]),
    ("Danish", &["da", "dan"]),
    ("Dutch", &["nl", "nld", "dut"]),
    ("English", &["en", "eng"]),
    ("Finnish", &["fi", "fin"]),
    ("French", &["fr", "fra", "fre"]),
    ("German", &["de", "deu", "ger"]),
    ("Greek", &["el", "ell", "gre"]),
    ("Hebrew", &["he", "heb"]),
    ("Hindi", &["hi", "hin"]),
    ("Hungarian", &["hu", "hun"]),
    ("Indonesian", &["id", "ind"]),
    ("Italian", &["it", "ita"]),
    ("Japanese", &["ja", "jpn"]),
    ("Korean", &["ko", "kor"]),
    ("Malayalam", &["ml", "mal"]),
    ("Marathi", &["mr", "mar"]),
    ("Norwegian", &["no", "nor", "nb", "nob"]),
    ("Persian", &["fa", "fas", "per"]),
    ("Polish", &["pl", "pol"]),
    ("Portuguese", &["pt", "por"]),
    ("Romanian", &["ro", "ron", "rum"]),
    ("Russian", &["ru", "rus"]),
    ("Spanish", &["es", "spa"]),
    ("Swedish", &["sv", "swe"]),
    ("Tamil", &["ta", "tam"]),
    ("Telugu", &["te", "tel"]),
    ("Thai", &["th", "tha"]),
    ("Turkish", &["tr", "tur"]),
    ("Ukrainian", &["uk", "ukr"]),
    ("Vietnamese", &["vi", "vie"]),
];

/// The name for the letters, or the letters themselves.
pub(crate) fn language(letters: &str) -> &str {
    let is_it = |codes: &[&str]| codes.iter().any(|it| letters.eq_ignore_ascii_case(it));
    let found = NAMES.iter().find(|(_, codes)| is_it(codes));
    found.map_or(letters, |(name, _)| name)
}

/// What a file calls a sound or subtitles, with their language.
pub(crate) fn track_name(title: Option<&str>, letters: Option<&str>) -> Option<String> {
    match (title, letters.map(language)) {
        (Some(title), Some(language)) if !title.contains(language) => {
            Some(format!("{title} ({language})"))
        }
        (Some(one), _) | (None, Some(one)) => Some(one.to_owned()),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_say_their_language_once() {
        assert_eq!(track_name(None, Some("GER")).unwrap(), "German");
        assert_eq!(
            track_name(Some("Songs"), Some("en")).unwrap(),
            "Songs (English)"
        );
        assert_eq!(
            track_name(Some("English (SDH)"), Some("eng")).unwrap(),
            "English (SDH)"
        );
        assert_eq!(track_name(None, Some("tlh")).unwrap(), "tlh");
        assert_eq!(track_name(None, None), None);
    }
}
