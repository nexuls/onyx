//! Which releases this copy follows, and what is started once it has ended.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use gpui_kit::{App, AppContext as _, Entity, Task};
use onyx_updates::{Installed, Restart, Source, Version};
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

/// Nobody waits for ever, for example for a drive that is gone.
const PATIENCE: Duration = Duration::from_secs(10);

/// Holds up the end until everything was written, then starts the new version if there is one.
///
/// GPUI gives what is left at the end 200 ms, and then the process is gone. That is too short
/// for a slow drive, and also for Windows, which looks for viruses in an installer before it
/// starts. So this blocks, which nobody sees, because the window is closed by now.
pub(crate) fn end_after(written: Task<()>, cx: &App) {
    let (tell, hear) = channel();
    cx.background_spawn(async move {
        written.await;
        // Nobody listens any more if it took too long.
        let _ = tell.send(());
    })
    .detach();
    finish(&hear, after_end(cx));
}

fn finish(written: &Receiver<()>, next: Option<Restart>) {
    if written.recv_timeout(PATIENCE).is_err() {
        log::error!("not everything was written before the end");
    }
    if let Some(Err(error)) = next.map(Restart::start) {
        log::error!("the new version could not be started: {error}");
    }
}

#[cfg(all(test, unix))]
#[allow(
    clippy::disallowed_methods,
    reason = "it writes only into a temporary folder"
)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::thread;

    use onyx_core::AbsPath;
    use onyx_testkit::Tree;

    use super::*;

    /// The next version of Onyx reads what this one has written.
    #[test]
    fn the_new_version_starts_after_slow_writing() {
        let tree = Tree::new(&[]);
        let (program, tabs, seen) = (tree.at("onyx"), tree.at("tabs"), tree.at("seen"));
        let script = format!(
            "#!/bin/sh\ncp '{0}' '{1}.new' && mv '{1}.new' '{1}'\n",
            tabs.display(),
            seen.display()
        );
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, PermissionsExt::from_mode(0o700)).unwrap();

        let (tell, hear) = channel();
        let writing = thread::spawn(move || {
            // Longer than GPUI would wait.
            thread::sleep(Duration::from_millis(400));
            std::fs::write(tabs, "all of them").unwrap();
            tell.send(()).unwrap();
        });
        finish(
            &hear,
            Some(Restart::Start(AbsPath::parse(program).unwrap())),
        );
        writing.join().unwrap();
        let is_there = (0..500).any(|_| {
            thread::sleep(Duration::from_millis(10));
            seen.exists()
        });
        assert!(is_there, "it was not started");
        assert_eq!(std::fs::read_to_string(seen).unwrap(), "all of them");
    }
}
