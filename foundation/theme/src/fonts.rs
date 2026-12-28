//! [`Fonts`]: which letters are used, and how large they are.

use onyx_core::Within;

/// The letters of the whole app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fonts {
    /// The family of all words but code. `None` for that of the system.
    pub interface: Option<String>,
    /// How large they are, in pixels. All other sizes follow this one.
    pub interface_size: Within<12, 20>,
    /// The family of code, in texts, diffs and terminals.
    pub code: Option<String>,
    /// How large code is, in pixels.
    pub code_size: Within<9, 24>,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            interface: None,
            interface_size: Within::nearest(15),
            code: None,
            code_size: Within::nearest(13),
        }
    }
}
