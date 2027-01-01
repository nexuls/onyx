//! [`finish`]: gives a file that a browser has loaded its name.

use std::path::{Path, PathBuf};

use onyx_core::AbsPath;
use onyx_fs::ChangeError;
use onyx_platform::browsing::free_name;

/// How often something else may take the name just before us.
const TRIES: usize = 20;

/// Browsers built on Chromium load files under a number. This renames one to what it wants
/// to be called, or to something like it if that is taken. Nothing is overwritten. Blocks.
///
/// # Errors
///
/// Fails if the system refuses. The file still has the number then.
pub fn finish(at: &Path, wish: &str) -> Result<PathBuf, ChangeError> {
    let from = AbsPath::parse(at).map_err(|_| ChangeError::Missing)?;
    let folder = from.parent().ok_or(ChangeError::Missing)?;
    for _ in 0..TRIES {
        let to = free_name(folder.as_path(), wish);
        let target = AbsPath::parse(&to).map_err(|_| ChangeError::Missing)?;
        match onyx_fs::rename(&from, &target) {
            Err(ChangeError::Exists) => {}
            Err(error) => return Err(error),
            Ok(()) => return Ok(to),
        }
    }
    Err(ChangeError::Exists)
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    #[test]
    fn a_file_gets_its_name_and_takes_no_others_place() {
        let place = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let mut file = std::fs::File::create_new(place.path().join(name)).unwrap();
            file.write_all(text.as_bytes()).unwrap();
        };
        write("a.zip", "mine");
        write("0f-1", "new");
        let file = finish(&place.path().join("0f-1"), "../a.zip").unwrap();
        assert_eq!(file, place.path().join("a (2).zip"));
        assert_eq!(std::fs::read_to_string(file).unwrap(), "new");
        let mine = std::fs::read_to_string(place.path().join("a.zip")).unwrap();
        assert_eq!(mine, "mine");
    }
}
