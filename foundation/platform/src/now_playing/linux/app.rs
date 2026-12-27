//! What MPRIS wants to know about Onyx itself.

use zbus::interface;

use super::super::Wish;
use super::OnWish;

/// The program itself.
pub(super) struct App {
    wish: OnWish,
}

impl App {
    pub(super) fn new(wish: OnWish) -> Self {
        Self { wish }
    }
}

#[expect(clippy::unused_self, reason = "the macro wants methods")]
#[interface(name = "org.mpris.MediaPlayer2")]
impl App {
    fn raise(&self) {
        (self.wish)(Wish::Show);
    }

    /// Other tabs may have something that is not saved, so the desktop cannot end Onyx.
    fn quit(&self) {}

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_raise(&self) -> bool {
        true
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn identity(&self) -> &'static str {
        "Onyx"
    }

    /// The desktop takes the icon from there.
    #[zbus(property(emits_changed_signal = "const"))]
    fn desktop_entry(&self) -> &'static str {
        "onyx"
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}
