//! Tests of what happens to the files when a drive goes, through the whole window.

use onyx_core::{ByteSize, Device, DormantVolume, Lock, Release, Volume, VolumeKind};
use onyx_places::{DriveError, DriveService, Passphrase};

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
