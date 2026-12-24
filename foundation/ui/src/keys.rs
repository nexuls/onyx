//! Key names that differ between systems.

/// A shortcut with the main modifier: Command on macOS, Ctrl elsewhere.
///
/// The Kit can resolve this while running, but then a typing mistake is found
/// while running, too.
///
/// ```
/// assert!(onyx_ui::main_key!("shift-t").ends_with("-shift-t"));
/// ```
#[macro_export]
macro_rules! main_key {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}
