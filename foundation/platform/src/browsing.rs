//! Shows pages of the web with an engine that is installed, and draws nothing itself
//! ([0028](../../../.agents/decisions/0028-browser-engines.md)).
//!
//! An [`Engine`] runs in processes of its own, without a window. It takes an [`Order`] for
//! each tab and answers with [`News`], among them finished pictures of the page. There are
//! two: WebKit, which a helper of Onyx drives, and any browser that is built on Chromium.
//! Whoever shows a tab need not know which of them works for it.
//!
//! Pages are not trusted. They reach files of this computer only through a [`Site`], which
//! the user has opened.

use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc;

use async_channel::Receiver;
use onyx_core::AbsPath;

pub use free_name::free_name;
pub use installed::{Browser, downloaded, installed};
pub use news::{Kind, MenuItem, News, Picture, Pointing, Saved};
pub use orders::{Answer, Button, Held, Key, Order, Session, TabId, Target, Viewport};
pub use site::{Denied, Piece, Site};

pub mod chromium;
mod free_name;
mod installed;
mod news;
mod orders;
mod site;
#[cfg(target_os = "linux")]
pub mod webkit;

#[cfg(not(target_os = "linux"))]
pub mod webkit {
    //! WebKit is used only where systems offer it as a library.

    use super::{Engine, Hearing, Start, StartError};

    /// Never, here.
    #[must_use]
    pub const fn is_installed() -> bool {
        false
    }

    /// There is nothing to start.
    ///
    /// # Errors
    ///
    /// Always.
    pub fn start(_: &Start) -> Result<(Engine, Hearing), StartError> {
        Err(StartError::Missing)
    }

    /// Never, here.
    #[must_use]
    pub const fn is_helper() -> bool {
        false
    }

    /// There is no helper.
    pub const fn serve() {}
}

/// Where an engine keeps what is not in a page.
#[derive(Clone, Debug)]
pub struct Start {
    /// Cookies and what else pages store. Nobody else uses this folder.
    pub data: AbsPath,
    /// What can be loaded again.
    pub cache: AbsPath,
    /// Where files go that the user loads.
    pub downloads: AbsPath,
}

/// Why no engine runs.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// It is not installed.
    #[error("the browser engine is not installed")]
    Missing,
    /// It is there, and does not work.
    #[error("the browser engine did not start: {0}")]
    Failed(#[from] io::Error),
}

/// What an engine says, and about which tab. It ends when the engine has ended.
pub type Hearing = Receiver<(TabId, News)>;

/// A running engine. It ends when this is dropped, with all of its tabs.
#[derive(Debug)]
pub struct Engine {
    orders: mpsc::Sender<(TabId, Order)>,
}

impl Engine {
    /// The other end belongs to a thread that ends the engine once no order can come.
    fn new() -> (Self, mpsc::Receiver<(TabId, Order)>) {
        let (orders, taken) = mpsc::channel();
        (Self { orders }, taken)
    }

    /// Passes an order on. Never blocks. If the engine has ended, nothing happens, and the
    /// end of its news has told so already.
    pub fn send(&self, tab: TabId, order: Order) {
        // Fails only then.
        let _ = self.orders.send((tab, order));
    }
}

/// Looks for a program in the folders where the system has them.
fn on_path(name: &str) -> Option<PathBuf> {
    let folders = std::env::var_os("PATH")?;
    let mut places = std::env::split_paths(&folders).map(|folder| folder.join(name));
    places.find(|file| file.is_absolute() && file.is_file())
}

/// Whether a name begins with a dot, which usually means that it is nobody's business.
fn is_hidden(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}
