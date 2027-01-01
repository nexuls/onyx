//! [`Choice`]: what draws pages, and [`Available`], what of it this computer has.

use onyx_fs::own_folder;
use onyx_platform::browsing::{Browser, Hearing, chromium, downloaded, installed, webkit};
pub use onyx_platform::browsing::{Engine, StartError};

use crate::{Locations, download};

/// What draws pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs, reason = "most are names of programs")]
pub enum Choice {
    /// The library of the system. It is the lightest.
    WebKit,
    Chromium,
    Chrome,
    Brave,
    Edge,
    Vivaldi,
    /// The one that Onyx has downloaded.
    Downloaded,
    /// Nothing in Onyx: pages open in the browser that the system uses.
    UsersBrowser,
}

onyx_fs::words!(Choice {
    Choice::WebKit => "webkit",
    Choice::Chromium => "chromium",
    Choice::Chrome => "chrome",
    Choice::Brave => "brave",
    Choice::Edge => "edge",
    Choice::Vivaldi => "vivaldi",
    Choice::Downloaded => "downloaded",
    Choice::UsersBrowser => "default browser",
});

impl Default for Choice {
    fn default() -> Self {
        // No other system offers it as a library.
        if cfg!(target_os = "linux") {
            Self::WebKit
        } else {
            Self::UsersBrowser
        }
    }
}

impl From<Browser> for Choice {
    fn from(browser: Browser) -> Self {
        match browser {
            Browser::Chromium => Self::Chromium,
            Browser::Chrome => Self::Chrome,
            Browser::Brave => Self::Brave,
            Browser::Edge => Self::Edge,
            Browser::Vivaldi => Self::Vivaldi,
        }
    }
}

impl Choice {
    /// The browser of the user that works for Onyx, if it is one.
    #[must_use]
    pub const fn browser(self) -> Option<Browser> {
        match self {
            Self::Chromium => Some(Browser::Chromium),
            Self::Chrome => Some(Browser::Chrome),
            Self::Brave => Some(Browser::Brave),
            Self::Edge => Some(Browser::Edge),
            Self::Vivaldi => Some(Browser::Vivaldi),
            Self::WebKit | Self::Downloaded | Self::UsersBrowser => None,
        }
    }

    /// What people call it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::WebKit => "WebKit",
            Self::Chromium => Browser::Chromium.name(),
            Self::Chrome => Browser::Chrome.name(),
            Self::Brave => Browser::Brave.name(),
            Self::Edge => Browser::Edge.name(),
            Self::Vivaldi => Browser::Vivaldi.name(),
            Self::Downloaded => "Downloaded Chromium",
            Self::UsersBrowser => "My default browser",
        }
    }

    /// Its folder.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::WebKit => "webkit",
            Self::Chromium => "chromium",
            Self::Chrome => "chrome",
            Self::Brave => "brave",
            Self::Edge => "edge",
            Self::Vivaldi => "vivaldi",
            Self::Downloaded => "downloaded",
            Self::UsersBrowser => "none",
        }
    }

    /// Starts it. Blocks for a moment.
    ///
    /// # Errors
    ///
    /// Fails if it is not there, or does not work.
    pub fn start(self, locations: &Locations) -> Result<(Engine, Hearing), StartError> {
        let start = locations.start(self);
        let program = match self {
            Self::UsersBrowser => return Err(StartError::Missing),
            Self::WebKit => None,
            Self::Downloaded => Some(download::program(locations).ok_or(StartError::Missing)?),
            Self::Chromium | Self::Chrome | Self::Brave | Self::Edge | Self::Vivaldi => {
                let found = self.browser().and_then(Browser::find);
                Some(found.ok_or(StartError::Missing)?)
            }
        };
        own_folder::make(&start.data)?;
        own_folder::make(&start.cache)?;
        match program {
            None => webkit::start(&start),
            Some(program) => chromium::start(&program, &start),
        }
    }
}

/// What this computer has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Available {
    /// Whether the library is installed.
    pub webkit: bool,
    /// Browsers of the user that can work for Onyx.
    pub browsers: Vec<Browser>,
    /// The version that Onyx has downloaded.
    pub downloaded: Option<String>,
    /// Whether there is one to download for this kind of computer.
    pub can_download: bool,
}

impl Available {
    /// Looks around. Blocks.
    #[must_use]
    pub fn look(locations: &Locations) -> Self {
        Self {
            webkit: webkit::is_installed(),
            browsers: installed(),
            downloaded: download::version(locations),
            can_download: downloaded().is_some(),
        }
    }

    /// Whether this can draw pages now, or in the browser of the user.
    #[must_use]
    pub fn has(&self, choice: Choice) -> bool {
        match choice {
            Choice::WebKit => self.webkit,
            Choice::Downloaded => self.downloaded.is_some(),
            Choice::UsersBrowser => true,
            Choice::Chromium | Choice::Chrome | Choice::Brave | Choice::Edge | Choice::Vivaldi => {
                choice
                    .browser()
                    .is_some_and(|it| self.browsers.contains(&it))
            }
        }
    }

    /// Another one that could draw pages in Onyx at once.
    #[must_use]
    pub fn instead_of(&self, choice: Choice) -> Option<Choice> {
        let browsers = self.browsers.iter().map(|it| Choice::from(*it));
        let all = [Choice::WebKit, Choice::Downloaded]
            .into_iter()
            .chain(browsers);
        let mut others = all.filter(|other| *other != choice);
        others.find(|other| self.has(*other))
    }
}

#[cfg(test)]
mod tests {
    use onyx_fs::Field as _;

    use super::*;

    #[test]
    fn each_browser_is_a_choice_and_comes_back() {
        for browser in Browser::ALL {
            let choice = Choice::from(browser);
            assert_eq!(choice.browser(), Some(browser));
            assert_eq!(Choice::read(&choice.write()), Some(choice));
            assert_eq!(choice.word(), choice.write());
        }
    }

    #[test]
    fn another_one_is_named_only_if_it_works() {
        let mut here = Available::default();
        assert_eq!(here.instead_of(Choice::WebKit), None);
        here.browsers = vec![Browser::Chrome];
        assert_eq!(here.instead_of(Choice::WebKit), Some(Choice::Chrome));
        assert_eq!(here.instead_of(Choice::Chrome), None);
        here.downloaded = Some("1".into());
        assert_eq!(here.instead_of(Choice::Chrome), Some(Choice::Downloaded));
    }
}
