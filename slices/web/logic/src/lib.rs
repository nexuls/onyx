//! The browser of Onyx without its looks: what an address means, which files a page on this
//! computer may use, which engine draws pages, and what the user has chosen about it.
//!
//! The engines themselves are in `onyx_platform::browsing`. None of them is part of Onyx
//! ([0028](../../../../.agents/decisions/0028-browser-engines.md)): one is a library of the
//! system, others are browsers that the user has, and one can be downloaded here.

mod address;
mod clearing;
mod download;
mod engine;
mod finishing;
mod locations;
mod search;
mod settings;
mod site;

pub use address::{Address, readable};
pub use clearing::{ConfirmedClearing, clear};
pub use download::{Download, Trouble};
pub use engine::{Available, Choice, Engine, StartError};
pub use finishing::finish;
pub use locations::Locations;
/// What an engine takes and tells.
pub use onyx_platform::browsing::{
    Answer, Button, Hearing, Held, Key, Kind, MenuItem, News, Order, Picture, Pointing, Saved,
    Session, Site, TabId, Target, Viewport,
};
pub use search::Search;
pub use settings::{LinksOpen, PagesOpen, Settings};
pub use site::{is_page, is_part, site_for};

/// Whether this process was started to draw pages, and not to be Onyx.
#[must_use]
pub fn is_helper() -> bool {
    onyx_platform::browsing::webkit::is_helper()
}

/// Draws pages until Onyx needs no more of them.
pub fn serve() {
    onyx_platform::browsing::webkit::serve();
}
