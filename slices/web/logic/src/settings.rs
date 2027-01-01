//! [`Settings`]: what the user has chosen about the browser.

use crate::{Choice, Search};

onyx_fs::stored! {
    /// The choices of the user about pages.
    pub struct Settings in "browser.json", "The settings of the browser" {
        /// What draws pages.
        engine: Choice = Choice::default(), "engine";
        /// How a file opens that is a page.
        pages: PagesOpen = PagesOpen::Editor, "files open in";
        /// Where links lead that are in other things than pages.
        links: LinksOpen = LinksOpen::UsersBrowser, "links open in";
        /// Where words in the address field go.
        search: Search = Search::DuckDuckGo, "search";
        /// What a new tab shows, as the user wrote it. Usually nothing.
        start_page: String = String::new(), "start page";
        /// Whether websites know the user again after the next start.
        keeps_logins: bool = true, "keep logins";
    }
}

/// How a file opens that is a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PagesOpen {
    /// As the text that it is.
    Editor,
    /// As people see it.
    Browser,
}

onyx_fs::words!(PagesOpen { PagesOpen::Editor => "editor", PagesOpen::Browser => "browser" });

/// Where links lead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinksOpen {
    /// To the browser that the system uses.
    UsersBrowser,
    /// To a tab of Onyx.
    Onyx,
}

onyx_fs::words!(LinksOpen { LinksOpen::UsersBrowser => "default browser", LinksOpen::Onyx => "onyx" });
