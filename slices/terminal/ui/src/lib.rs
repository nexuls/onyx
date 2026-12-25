//! A terminal in a tab.
//!
//! [`TerminalView`] starts a shell in a folder, draws its screen, and gives it
//! the keys and the mouse. Nearly every key belongs to the shell, so the few
//! that Onyx keeps have Shift and Control together.

mod actions;
mod looks;
mod terminal_view;

pub use actions::{
    CONTEXT, CopyText, LookBack, LookForward, OpenShell, PasteText, SelectEverything, init,
    shortcuts,
};
pub use terminal_view::{TerminalEvent, TerminalView};
