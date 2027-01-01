//! [`Search`]: where words go that are no address.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

/// A website that searches the web.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(missing_docs, reason = "they are names")]
pub enum Search {
    #[default]
    DuckDuckGo,
    Google,
    Bing,
    Brave,
    Ecosia,
    Startpage,
}

onyx_fs::words!(Search {
    Search::DuckDuckGo => "duckduckgo",
    Search::Google => "google",
    Search::Bing => "bing",
    Search::Brave => "brave",
    Search::Ecosia => "ecosia",
    Search::Startpage => "startpage",
});

/// All that could mean something in an address.
const QUERY: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_');

impl Search {
    /// All of them.
    pub const ALL: [Self; 6] = [
        Self::DuckDuckGo,
        Self::Google,
        Self::Bing,
        Self::Brave,
        Self::Ecosia,
        Self::Startpage,
    ];

    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Google => "Google",
            Self::Bing => "Bing",
            Self::Brave => "Brave Search",
            Self::Ecosia => "Ecosia",
            Self::Startpage => "Startpage",
        }
    }

    /// Its own page.
    #[must_use]
    pub const fn home(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Google => "https://www.google.com/",
            Self::Bing => "https://www.bing.com/",
            Self::Brave => "https://search.brave.com/",
            Self::Ecosia => "https://www.ecosia.org/",
            Self::Startpage => "https://www.startpage.com/",
        }
    }

    /// The address that searches for these words.
    #[must_use]
    pub fn address(self, words: &str) -> String {
        let before = match self {
            Self::DuckDuckGo => "https://duckduckgo.com/?q=",
            Self::Google => "https://www.google.com/search?q=",
            Self::Bing => "https://www.bing.com/search?q=",
            Self::Brave => "https://search.brave.com/search?q=",
            Self::Ecosia => "https://www.ecosia.org/search?q=",
            Self::Startpage => "https://www.startpage.com/sp/search?query=",
        };
        format!("{before}{}", utf8_percent_encode(words, QUERY))
    }
}
