//! Publishes the places again whenever they change.

use std::io;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use onyx_platform::drives::DriveService;
use onyx_platform::volumes::{VolumeChanges, volumes};

use crate::Places;

/// How full a drive is changes without a signal, so it is read now and then.
const REFRESH: Duration = Duration::from_secs(10);

/// Calls `publish` with the current places, and again after every change until
/// it breaks. Runs on its own thread, because drives may take long to answer.
///
/// # Errors
///
/// Fails when no thread can be started.
pub fn follow(
    drives: Arc<dyn DriveService>,
    publish: impl FnMut(Places) -> ControlFlow<()> + Send + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("places".into())
        .spawn(move || run(&*drives, publish))
        .map(drop)
}

fn run(drives: &dyn DriveService, mut publish: impl FnMut(Places) -> ControlFlow<()>) {
    // Before the first look, so that nothing is missed in between.
    let mut changes = VolumeChanges::new();
    let mut last = None;
    loop {
        let mut volumes = volumes();
        let dormant = drives.survey(&mut volumes);
        let places = Places {
            folders: onyx_platform::user_folders(),
            volumes,
            dormant,
        };
        if last.as_ref() != Some(&places) {
            if publish(places.clone()).is_break() {
                return;
            }
            last = Some(places);
        }
        let waited = match &mut changes {
            Ok(changes) => changes.wait(REFRESH),
            Err(error) => Err(io::Error::new(error.kind(), error.to_string())),
        };
        if let Err(error) = waited {
            log::warn!("drives will not appear by themselves: {error}");
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use onyx_platform::drives::NoDrives;

    use super::*;

    #[test]
    fn the_first_places_arrive_without_a_change() {
        let (sender, places) = mpsc::channel();
        follow(Arc::new(NoDrives), move |places| {
            let _ = sender.send(places);
            ControlFlow::Break(())
        })
        .unwrap();
        places.recv_timeout(Duration::from_secs(10)).unwrap();
        // The thread has ended, and with it the sender.
        assert!(places.recv().is_err());
    }
}
