//! Mounts a drive that the user goes to, and takes one away.
//!
//! The list itself is not touched here. It follows the system, so the line of a drive
//! changes when the drive has really changed, whoever did it.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use gpui_kit::{AsyncApp, Context, WeakEntity};
use onyx_core::{AbsPath, Device, DormantVolume, Lock, Release, Volume};
use onyx_places::{DriveError, DriveService, Spot};

use super::{PlaceEvent, PlacesView};

/// So often a busy drive is asked again, and after this time. Whoever used it in this window
/// was told to let go, and needs a moment for that.
const TRIES: usize = 4;
const MOMENT: Duration = Duration::from_millis(300);

fn patiently(release: impl Fn() -> Result<(), DriveError>) -> Result<(), DriveError> {
    for _ in 1..TRIES {
        match release() {
            Err(DriveError::Busy) => thread::sleep(MOMENT),
            answer => return answer,
        }
    }
    release()
}

impl PlacesView {
    /// Who mounts and ejects.
    #[must_use]
    pub fn drives(&self) -> Arc<dyn DriveService> {
        Arc::clone(&self.drives)
    }

    /// Whether something is being done with a drive at the moment.
    pub(super) fn is_busy(&self, spot: Spot<'_>) -> bool {
        let device = match spot {
            Spot::Dormant(volume) => Some(&volume.device),
            Spot::Drive(volume) => volume.release.device(),
            Spot::Standard(..) | Spot::Trash | Spot::Pinned(_) => None,
        };
        device.is_some_and(|device| self.busy.contains(device))
    }

    /// Mounts a drive, and then goes there. A locked one needs its passphrase first, and
    /// asking for that is not the business of the sidebar.
    pub(super) fn wake(
        &mut self,
        volume: &DormantVolume,
        event: fn(AbsPath) -> PlaceEvent,
        cx: &mut Context<Self>,
    ) {
        match volume.lock {
            Lock::Locked => cx.emit(PlaceEvent::PassphraseWanted(volume.clone())),
            Lock::Open => {
                let device = volume.device.clone();
                let title = format!("“{}” could not be mounted", volume.name);
                self.with_drive(
                    device.clone(),
                    title,
                    move |drives| drives.mount(&device),
                    move |folder, cx| cx.emit(event(folder)),
                    cx,
                );
            }
        }
    }

    /// Takes a drive away, if that is possible at all.
    pub(super) fn release(&mut self, volume: &Volume, cx: &mut Context<Self>) {
        let release = volume.release.clone();
        let (device, verb) = match &release {
            Release::Never => return,
            Release::Unmount(device) => (device.clone(), "unmounted"),
            Release::Eject(device) => (device.clone(), "ejected"),
        };
        cx.emit(PlaceEvent::DriveLeaving(volume.folder.clone()));
        self.with_drive(
            device,
            format!("“{}” could not be {verb}", volume.name),
            move |drives| patiently(|| drives.release(&release)),
            // The list hears about it from the system.
            |(), _| {},
            cx,
        );
    }

    /// The same for the drive at the cursor.
    pub(super) fn release_at_cursor(&mut self, cx: &mut Context<Self>) {
        let volume = match self.board.spots().nth(self.cursor()) {
            Some(Spot::Drive(volume)) => volume.clone(),
            Some(Spot::Standard(..) | Spot::Trash | Spot::Pinned(_) | Spot::Dormant(_)) | None => {
                return;
            }
        };
        self.release(&volume, cx);
    }

    /// Does something with a drive on a thread of its own. The system may ask the user
    /// for a password, and a slow drive is written to for minutes before it lets go.
    fn with_drive<T: Send + 'static>(
        &mut self,
        device: Device,
        title: String,
        work: impl FnOnce(&dyn DriveService) -> Result<T, DriveError> + Send + 'static,
        then: impl FnOnce(T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        // A second click is not a second wish.
        if self.busy.contains(&device) {
            return;
        }
        let (sender, answer) = async_channel::bounded(1);
        let drives = Arc::clone(&self.drives);
        let started = thread::Builder::new().name("drive".into()).spawn(move || {
            // Nobody listens any more if the window was closed.
            let _ = sender.send_blocking(work(&*drives));
        });
        if let Err(error) = started {
            let reason = error.to_string();
            cx.emit(PlaceEvent::DriveRefused { title, reason });
            return;
        }
        self.busy.push(device.clone());
        cx.notify();
        cx.spawn(async move |view: WeakEntity<Self>, cx: &mut AsyncApp| {
            let answer = answer.recv().await;
            // Fails only when the window was closed.
            let _ = view.update(cx, |view, cx| {
                view.busy.retain(|busy| *busy != device);
                cx.notify();
                match answer {
                    Ok(Ok(done)) => then(done, cx),
                    // The user did that, and knows it.
                    Ok(Err(DriveError::Cancelled)) => {}
                    Ok(Err(error)) => {
                        let reason = format!("{error}.");
                        cx.emit(PlaceEvent::DriveRefused { title, reason });
                    }
                    Err(_) => log::error!("nobody answered about a drive"),
                }
            });
        })
        .detach();
    }
}
