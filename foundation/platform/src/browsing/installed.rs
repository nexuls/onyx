//! Finds browsers that are built on Chromium, since any of them can draw pages for Onyx.

use std::path::PathBuf;

use super::on_path;

/// A browser that can work as an engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs, reason = "they are names")]
pub enum Browser {
    Chromium,
    Chrome,
    Edge,
    Brave,
    Vivaldi,
}

impl Browser {
    /// All of them, the plainest first.
    pub const ALL: [Self; 5] = [
        Self::Chromium,
        Self::Chrome,
        Self::Brave,
        Self::Edge,
        Self::Vivaldi,
    ];

    /// Its name for people.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Chromium => "Chromium",
            Self::Chrome => "Google Chrome",
            Self::Edge => "Microsoft Edge",
            Self::Brave => "Brave",
            Self::Vivaldi => "Vivaldi",
        }
    }

    /// What its programs are called in packages.
    const fn programs(self) -> &'static [&'static str] {
        match self {
            Self::Chromium => &["chromium", "chromium-browser"],
            Self::Chrome => &["google-chrome-stable", "google-chrome"],
            Self::Edge => &["microsoft-edge-stable", "microsoft-edge"],
            Self::Brave => &["brave", "brave-browser"],
            Self::Vivaldi => &["vivaldi-stable", "vivaldi"],
        }
    }

    /// Its program, if it is installed. Blocks.
    #[must_use]
    pub fn find(self) -> Option<PathBuf> {
        if !super::chromium::CAN_RUN {
            return None;
        }
        self.programs().iter().find_map(|name| on_path(name))
    }
}

/// Those that are installed. Blocks.
#[must_use]
pub fn installed() -> Vec<Browser> {
    let all = Browser::ALL.into_iter();
    all.filter(|browser| browser.find().is_some()).collect()
}

/// Which download of Chromium fits this computer, in the words of its makers.
#[must_use]
pub const fn downloaded() -> Option<&'static str> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("linux64")
    } else {
        None
    }
}
