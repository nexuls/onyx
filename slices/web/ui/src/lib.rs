//! What the user sees of the browser: a tab with a page, and what surrounds it.
//!
//! [`WebModel`] keeps the one engine that all tabs share, and passes on what it tells. A
//! [`WebView`] is one tab: the address, the picture of the page, and what the page asks.
//! Opening tabs, editors and other programs is left to the app, which hears a [`WebEvent`].

mod actions;
mod model;
mod web_view;

pub use actions::{BROWSER, init, shortcuts};
pub use model::{Fetching, WebModel};
pub use web_view::{Goal, WebEvent, WebView};
