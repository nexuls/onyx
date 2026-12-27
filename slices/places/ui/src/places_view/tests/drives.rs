//! Tests of mounting and ejecting from the sidebar, with drives that are only pretended.

use std::sync::atomic::{AtomicBool, Ordering};

use onyx_core::{ByteSize, Lock};
use onyx_places::{DriveError, Passphrase};

use super::*;

/// Mounts only `stick`.
pub(super) struct Pretended;

impl DriveService for Pretended {
    fn survey(&self, _: &mut [Volume]) -> Vec<DormantVolume> {
        Vec::new()
    }

    fn mount(&self, device: &Device) -> Result<AbsPath, DriveError> {
        match device.name() {
            "stick" => Ok(path("stick")),
            "asks" => Err(DriveError::Cancelled),
            _ => Err(DriveError::Gone),
        }
    }

    fn unlock(&self, _: &Device, _: &Passphrase) -> Result<AbsPath, DriveError> {
        Err(DriveError::NotOffered)
    }

    fn release(&self, _: &Release) -> Result<(), DriveError> {
        Err(DriveError::NotOffered)
    }
}

fn dormant(name: &str, lock: Lock) -> DormantVolume {
    DormantVolume {
        name: name.into(),
        device: Device::named(name),
        kind: VolumeKind::Removable,
        size: ByteSize::new(8_000_000_000),
        lock,
    }
}

#[gpui_kit::test]
async fn a_drive_is_mounted_when_somebody_goes_there(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (window, view, events) = open(cx).await;
    let locked = dormant("locked", Lock::Locked);
    let mut there = places(&["Backup"]);
    there.dormant = vec![
        dormant("stick", Lock::Open),
        dormant("broken", Lock::Open),
        dormant("asks", Lock::Open),
        locked.clone(),
    ];
    cx.update(|cx| view.update(cx, |view, cx| view.show(there, cx)));

    // The drive says that it is on its way, and a second wish changes nothing.
    cx.simulate_keystrokes(window, "end up up up enter enter");
    assert_eq!(events.recv().await, Ok(PlaceEvent::Chosen(path("stick"))));
    cx.simulate_keystrokes(window, main_key!("enter"));
    let wanted = PlaceEvent::NewTabWanted(path("stick"));
    assert_eq!(events.recv().await, Ok(wanted));
    cx.simulate_keystrokes(window, "down enter");
    let refused = PlaceEvent::DriveRefused {
        title: "“broken” could not be mounted".into(),
        reason: "The drive is no longer there.".into(),
    };
    assert_eq!(events.recv().await, Ok(refused));
    // Whoever closes the question of the system needs no message about it.
    cx.simulate_keystrokes(window, "down enter down enter");
    let wanted = PlaceEvent::PassphraseWanted(locked);
    assert_eq!(events.recv().await, Ok(wanted));
    cx.run_until_parked();
    assert!(events.try_recv().is_err());
}

/// Writes down what goes, except for `busy`. Somebody lets go of the others only
/// after the first try.
struct Recorded(async_channel::Sender<Release>, AtomicBool);

impl DriveService for Recorded {
    fn survey(&self, _: &mut [Volume]) -> Vec<DormantVolume> {
        Vec::new()
    }

    fn mount(&self, _: &Device) -> Result<AbsPath, DriveError> {
        Err(DriveError::NotOffered)
    }

    fn unlock(&self, _: &Device, _: &Passphrase) -> Result<AbsPath, DriveError> {
        Err(DriveError::NotOffered)
    }

    fn release(&self, release: &Release) -> Result<(), DriveError> {
        let is_busy = match release.device().map(Device::name) {
            Some("busy") => true,
            _ => self.1.swap(false, Ordering::Relaxed),
        };
        if is_busy {
            return Err(DriveError::Busy);
        }
        self.0.try_send(release.clone()).unwrap();
        Ok(())
    }
}

#[gpui_kit::test]
async fn a_drive_is_taken_away_with_a_key_or_its_button(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (window, view, events) = open(cx).await;
    let (sender, released) = async_channel::unbounded();
    let mut there = places(&["a", "b", "c"]);
    let stick = Release::Eject(Device::named("stick"));
    let busy = Release::Unmount(Device::named("busy"));
    let ways = [stick.clone(), busy, Release::Never];
    for (volume, release) in there.volumes.iter_mut().zip(ways) {
        volume.release = release;
    }
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.drives = Arc::new(Recorded(sender, AtomicBool::new(true)));
            view.show(there, cx);
        });
    });
    // The one from before is no longer there.
    let left = PlaceEvent::DriveLeft(vec![path("Backup")]);
    assert_eq!(events.try_recv(), Ok(left));
    // Nothing happens to a folder, or to a drive that has to stay.
    let eject = main_key!("e");
    cx.simulate_keystrokes(window, &format!("home {eject} end {eject} up {eject}"));
    // Films and others are told to let go.
    let leaving = |name: &str| PlaceEvent::DriveLeaving(path(name));
    assert_eq!(events.recv().await, Ok(leaving("b")));
    let refused = events.recv().await.unwrap();
    assert!(
        matches!(&refused, PlaceEvent::DriveRefused { title, reason }
            if title == "“b” could not be unmounted" && reason.starts_with("Something is still")),
        "{refused:?}"
    );
    assert!(released.try_recv().is_err());
    cx.simulate_keystrokes(window, &format!("up {eject}"));
    assert_eq!(events.recv().await, Ok(leaving("a")));
    assert_eq!(released.recv().await, Ok(stick.clone()));
    let is_busy = |cx: &mut TestAppContext| cx.update(|cx| !view.read(cx).busy.is_empty());
    while is_busy(cx) {
        cx.run_until_parked();
    }

    // The same with the mouse, on the button that is there while the pointer is.
    let mut screen = VisualTestContext::from_window(window, cx);
    screen.run_until_parked();
    let line = screen.update(|window, _| window.find_by_label("a").bounds());
    let button = point(line.right() - px(16.0), line.top() + px(14.0));
    screen.simulate_mouse_move(button, None, Modifiers::default());
    screen.simulate_click(button, Modifiers::default());
    assert_eq!(released.recv().await, Ok(stick));
    assert_eq!(events.try_recv(), Ok(leaving("a")));
    // It was no click on the drive.
    assert!(events.try_recv().is_err());
}
