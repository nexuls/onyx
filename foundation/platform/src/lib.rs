//! Services of the operating system, behind traits.
//!
//! The rest of Onyx asks for a service and does not know which system answers.
//! `cfg(target_os)` therefore appears only here and in `onyx-fs`. All calls may
//! block, so they must not run on the UI thread.

pub mod accounts;
pub mod apps;
pub mod awake;
pub mod browsing;
pub mod clipboard;
pub mod confined;
mod console;
pub mod default_app;
pub mod drives;
pub mod ffmpeg;
pub mod file_chooser;
pub mod file_manager;
#[cfg(all(unix, not(target_os = "macos")))]
mod file_types;
mod folders;
mod foreground;
mod launch;
mod lock_in;
mod notify;
pub mod now_playing;
pub mod office;
#[cfg(all(test, target_os = "linux"))]
mod private_bus;
#[cfg(target_os = "linux")]
mod served;
mod terminal;
pub mod themes;
pub mod together;
mod user_folders;
pub mod volumes;
pub mod web;

pub use console::without_console;
pub use folders::{
    cache_folder, data_folder, home_folder, settings_folder, thumbnail_folder, trash_folder,
};
pub use foreground::bring_to_front;
pub use launch::start_program;
pub use notify::{CAN_NOTIFY, NotifyError, notify};
pub use terminal::{TerminalError, open_terminal, open_terminal_with};
pub use user_folders::user_folders;
