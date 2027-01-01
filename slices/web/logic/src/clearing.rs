//! [`clear`]: forgets what websites have stored.

use std::io;

use onyx_fs::own_folder;

use crate::{Choice, Locations};

/// The user was asked, and said that it shall be gone. It cannot be brought back.
#[derive(Debug)]
pub struct ConfirmedClearing(());

impl ConfirmedClearing {
    /// Call this only from the answer to a question.
    #[must_use]
    pub const fn by_user() -> Self {
        Self(())
    }
}

/// Deletes cookies, logins and the cache of every engine, but no engine and no download. No
/// engine may run meanwhile. Blocks.
///
/// # Errors
///
/// Fails if the system refuses. Some of it may be gone then.
pub fn clear(locations: &Locations, _: ConfirmedClearing) -> io::Result<()> {
    let browsers = onyx_platform::browsing::Browser::ALL.map(Choice::from);
    let others = [Choice::WebKit, Choice::Downloaded];
    for engine in browsers.into_iter().chain(others) {
        let start = locations.start(engine);
        own_folder::remove(&start.data)?;
        own_folder::remove(&start.cache)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use onyx_core::AbsPath;

    use super::*;

    #[test]
    fn everything_goes_but_the_engine_and_the_downloads() {
        let place = tempfile::tempdir().unwrap();
        let folder = AbsPath::parse(place.path()).unwrap();
        let locations = Locations::inside(&folder);
        let start = locations.start(Choice::WebKit);
        for folder in [&start.data, &start.cache, &locations.program()] {
            own_folder::make(folder).unwrap();
        }
        std::fs::File::create_new(place.path().join("mine.zip")).unwrap();
        clear(&locations, ConfirmedClearing::by_user()).unwrap();
        assert!(!start.data.as_path().exists() && !start.cache.as_path().exists());
        assert!(locations.program().as_path().exists());
        assert!(place.path().join("mine.zip").exists());
    }
}
