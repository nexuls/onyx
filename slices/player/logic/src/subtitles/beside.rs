//! Finds files with subtitles that lie beside a film and are called like it: `film.srt`, or
//! `film.de.srt`.

use std::path::Path;

use onyx_core::AbsPath;

const ENDINGS: [&str; 4] = ["srt", "vtt", "ass", "ssa"];

/// A file with subtitles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleFile {
    /// Where it is.
    pub path: AbsPath,
    /// What its name says besides that of the film, mostly the language.
    pub name: Option<String>,
}

/// All of them, by their names. Blocks.
#[must_use]
pub fn subtitles_beside(film: &AbsPath) -> Vec<SubtitleFile> {
    let stem = film.as_path().file_stem();
    let (Some(folder), Some(stem)) = (film.parent(), stem) else {
        return Vec::new();
    };
    let list = std::fs::read_dir(folder.as_path());
    let mut found: Vec<_> = list
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = rest(&path, Path::new(stem))?;
            let path = AbsPath::parse(path).ok()?;
            let name = Some(name).filter(|name| !name.is_empty());
            Some(SubtitleFile { path, name })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// What the name of the file says besides that of the film, which may be nothing. `None` if
/// it does not belong to the film.
fn rest(path: &Path, film: &Path) -> Option<String> {
    let ending = path.extension()?.to_str()?;
    let is_script = ENDINGS.iter().any(|it| ending.eq_ignore_ascii_case(it));
    let bytes = path.file_stem()?.as_encoded_bytes();
    let rest = bytes.strip_prefix(film.as_os_str().as_encoded_bytes())?;
    if !is_script {
        return None;
    }
    match rest.split_first() {
        None => Some(String::new()),
        Some((b'.' | b'-' | b'_' | b' ', name)) => Some(String::from_utf8_lossy(name).into_owned()),
        // Another film, whose name only begins like this one.
        Some(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_of_this_film_belong_to_it() {
        let rest = |name| rest(Path::new(name), Path::new("sea"));
        assert_eq!(rest("sea.srt"), Some(String::new()));
        assert_eq!(rest("sea.de.SRT"), Some("de".into()));
        assert_eq!(rest("seaside.srt"), None);
        assert_eq!(rest("sea.txt"), None);
    }
}
