//! Which releases this copy follows, and what is started once it has ended.

use std::sync::Arc;

use gpui_kit::{App, AppContext as _, Entity, Task};
use onyx_updates::{Installed, Source, Version};
use onyx_updates_ui::UpdateModel;

use crate::shell::after_end;

/// Looks for new versions of this copy.
pub(crate) fn model(cx: &mut App) -> Entity<UpdateModel> {
    let other = other_source();
    // Who builds Onyx has a newer one.
    let is_released = !cfg!(debug_assertions) || other.is_some();
    let source = other.unwrap_or_else(Source::github);
    cx.new(|cx| {
        let mut model = UpdateModel::new(source, Arc::new(Installed::find), Version::own());
        if is_released {
            model.look_regularly(cx);
        }
        model
    })
}

/// A server on this computer, to try an update without a release. A released Onyx must not
/// listen to such a wish, since it decides which programs are trusted.
#[cfg(debug_assertions)]
fn other_source() -> Option<Source> {
    let server = std::env::var("ONYX_UPDATES_FROM").ok()?;
    let key = std::fs::read(std::env::var_os("ONYX_UPDATES_KEY")?).ok()?;
    Some(Source::at(&server, onyx_updates::Key::parse(&key)?))
}

#[cfg(not(debug_assertions))]
const fn other_source() -> Option<Source> {
    None
}

/// Starts the new version once everything was written, or it would begin with old tabs.
pub(crate) fn start_after(written: Task<()>, cx: &App) -> Task<()> {
    let Some(restart) = after_end(cx) else {
        return written;
    };
    cx.background_spawn(async move {
        written.await;
        if let Err(error) = restart.start() {
            log::error!("the new version could not be started: {error}");
        }
    })
}
