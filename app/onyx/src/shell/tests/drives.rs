//! Tests of going to a drive, unlocking it and taking it away, through the whole window.

use onyx_core::{ByteSize, Device, DormantVolume, Lock, Release, Volume, VolumeKind};
use onyx_places::{DriveError, DriveService, Passphrase};

use super::git::{click, wait_for_label};
use super::transfers::press;
use super::*;

/// Its drives are folders below this one. One of them opens with `sesame`.
pub(super) struct Pretended(pub(super) AbsPath);

impl Pretended {
    fn folder(&self, device: &Device) -> AbsPath {
        self.0.join(&EntryName::parse(device.name()).unwrap())
    }
}

impl DriveService for Pretended {
    fn survey(&self, _: &mut [Volume]) -> Vec<DormantVolume> {
        Vec::new()
    }

    fn mount(&self, _: &Device) -> Result<AbsPath, DriveError> {
        Err(DriveError::NotAllowed)
    }

    fn unlock(&self, device: &Device, passphrase: &Passphrase) -> Result<AbsPath, DriveError> {
        match passphrase.reveal() {
            "sesame" => Ok(self.folder(device)),
            _ => Err(DriveError::WrongPassphrase),
        }
    }

    fn release(&self, _: &Release) -> Result<(), DriveError> {
        Ok(())
    }
}

/// A drive with this name that is not mounted.
pub(super) fn dormant(name: &str, lock: Lock) -> DormantVolume {
    DormantVolume {
        name: name.into(),
        device: Device::named(name),
        kind: VolumeKind::Removable,
        size: ByteSize::new(8_000_000_000),
        lock,
    }
}

fn show(shell: &Entity<Shell>, places: Places, cx: &mut TestAppContext) {
    cx.update(|cx| {
        let view = shell.read(cx).places.clone();
        view.update(cx, |view, cx| view.show(places, cx));
    });
}

#[gpui_kit::test]
async fn a_locked_drive_opens_with_its_passphrase(cx: &mut TestAppContext) {
    let tree = Tree::new(&["secret/", "secret/a = 1", "x = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    let places = Places {
        dormant: vec![dormant("open", Lock::Open), dormant("secret", Lock::Locked)],
        ..Places::default()
    };
    show(&shell, places, cx);
    // Trouble is told, and the files stay where they are.
    press(window, "shift-f9 end up enter", cx);
    wait_for_label(window, "“open” could not be mounted", cx);
    press(window, "shift-f9 end enter", cx);
    wait_for_label(window, "Unlock “secret”", cx);
    cx.simulate_input(window, "guess");
    press(window, "enter", cx);
    wait_for_label(window, "That is not the passphrase of this drive.", cx);
    press(window, main_key!("a"), cx);
    cx.simulate_input(window, "sesame");
    click(window, "Unlock", cx);
    wait_for_status(&shell, "1 item", cx);
    cx.update(|cx| assert!(!shell.read(cx).has_dialog()));

    // Nobody has to unlock anything.
    press(window, "shift-f9 end enter", cx);
    wait_for_label(window, "Unlock “secret”", cx);
    press(window, "escape", cx);
    cx.update(|cx| assert!(!shell.read(cx).has_dialog()));
}

#[gpui_kit::test]
async fn files_are_left_when_their_drive_goes(cx: &mut TestAppContext) {
    let tree = Tree::new(&["home/", "home/x = 1", "stick/", "stick/a/", "stick/b = 1"]);
    let folder = |name: &str| AbsPath::parse(tree.at(name)).unwrap();
    let (_, shell) = open(folder("stick/a"), cx).await;
    wait_for_status(&shell, "0 items", cx);
    cx.update(|cx| shell.update(cx, |shell, _| shell.home = Some(folder("home"))));
    let volume = |name: &str| Volume {
        name: name.into(),
        folder: folder(name),
        kind: VolumeKind::Removable,
        capacity: None,
        release: Release::Never,
    };
    for volumes in [vec![volume("home"), volume("stick")], vec![volume("home")]] {
        let places = Places {
            volumes,
            ..Places::default()
        };
        show(&shell, places, cx);
    }
    wait_for_status(&shell, "1 item", cx);
    let shown = cx.update(|cx| shell.read(cx).files.read(cx).folder(cx));
    assert_eq!(shown, folder("home"));
}
