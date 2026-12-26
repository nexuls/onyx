//! Tests of what follows from the objects of the service, with made-up drives.

use onyx_core::AbsPath;
use zbus::names::OwnedInterfaceName;
use zbus::{OwnedObjectPath, Variant};

use super::*;

/// A block on a USB stick, unless the test changes that.
fn block(content: Content) -> Block {
    Block {
        content,
        drive: Some("stick".into()),
        backing: None,
        name: String::new(),
        size: 8_000_000_000,
        hidden: false,
        internal: false,
    }
}

fn files(folders: &[&str]) -> Content {
    Content::Files(folders.iter().map(PathBuf::from).collect())
}

fn objects(blocks: Vec<(&str, Block)>, farewell: Farewell) -> Objects {
    let blocks = blocks.into_iter();
    Objects {
        blocks: blocks.map(|(path, block)| (path.into(), block)).collect(),
        drives: [("stick".into(), farewell)].into(),
    }
}

/// How the volume at this folder can be taken away.
fn release(objects: &Objects, folder: &str) -> Release {
    let volume = Volume {
        name: String::new(),
        folder: AbsPath::parse(folder).unwrap(),
        kind: VolumeKind::Internal,
        capacity: None,
        release: Release::Never,
    };
    objects.release(&volume, Some(Path::new("/home/me")))
}

#[test]
fn drives_that_show_no_files_are_listed() {
    let locked = Block {
        name: "Secrets".into(),
        ..block(Content::Encrypted(None))
    };
    let hidden = Block {
        hidden: true,
        ..block(files(&[]))
    };
    let internal = Block {
        name: "Windows".into(),
        internal: true,
        drive: None,
        ..block(files(&[]))
    };
    let blocks = vec![
        ("a", block(files(&[]))),
        ("b", block(files(&["/mnt"]))),
        ("c", locked),
        ("d", hidden),
        ("e", internal),
        ("f", block(Content::Other)),
        ("g", block(Content::Encrypted(Some("h".into())))),
    ];
    let dormant = objects(blocks, Farewell::Nothing).dormant();
    let found: Vec<_> = dormant
        .iter()
        .map(|volume| (volume.name.as_str(), volume.kind, volume.lock))
        .collect();
    assert_eq!(
        found,
        [
            ("Windows", VolumeKind::Internal, Lock::Open),
            ("Secrets", VolumeKind::Removable, Lock::Locked),
            ("Unnamed drive", VolumeKind::Removable, Lock::Open),
        ]
    );
}

#[test]
fn a_stick_goes_as_a_whole() {
    let inside = Block {
        backing: Some("b".into()),
        drive: None,
        ..block(files(&["/run/media/me/secret"]))
    };
    let blocks = vec![
        ("a", block(files(&["/run/media/me/a", "/srv/again"]))),
        ("b", block(Content::Encrypted(Some("c".into())))),
        ("c", inside),
    ];
    let objects = objects(blocks, Farewell::PowerOff);
    let eject = Release::Eject(Device::named("stick"));
    // Also from what is inside of the encrypted part.
    assert_eq!(release(&objects, "/run/media/me/a"), eject);
    assert_eq!(release(&objects, "/run/media/me/secret"), eject);
    let steps = [
        Step::Unmount("a".into()),
        Step::Unmount("a".into()),
        Step::Unmount("c".into()),
        Step::Lock("b".into()),
        Step::PowerOff("stick".into()),
    ];
    assert_eq!(objects.steps(&eject).unwrap(), steps);
    assert_eq!(objects.steps(&Release::Eject(Device::named("gone"))), None);
}

#[test]
fn what_the_system_needs_stays() {
    let built_in = |folders: &[&str]| Block {
        internal: true,
        ..block(files(folders))
    };
    let blocks = vec![
        ("a", built_in(&["/"])),
        ("b", built_in(&["/home"])),
        ("c", built_in(&["/media/D"])),
    ];
    let laptop = objects(blocks, Farewell::Nothing);
    assert_eq!(release(&laptop, "/"), Release::Never);
    assert_eq!(release(&laptop, "/home"), Release::Never);
    // The service does not know it.
    assert_eq!(release(&laptop, "/mnt/nas"), Release::Never);
    let unmount = Release::Unmount(Device::named("c"));
    assert_eq!(release(&laptop, "/media/D"), unmount);
    assert_eq!(laptop.steps(&unmount).unwrap(), [Step::Unmount("c".into())]);

    // A system that was started from a stick, with another volume beside it.
    let blocks = vec![
        ("a", block(files(&["/"]))),
        ("b", block(files(&["/mnt/rest"]))),
    ];
    let live = objects(blocks, Farewell::PowerOff);
    assert_eq!(release(&live, "/mnt/rest"), Release::Never);
}

#[test]
fn the_answer_of_the_service_is_read() {
    let value = |value: Variant<'_>| OwnedVariant::try_from(value).unwrap();
    let path = |text: &str| ObjectPath::try_from(text.to_owned()).unwrap();
    let interface = |name: &str, properties: Vec<(&str, OwnedVariant)>| {
        let name = format!("org.freedesktop.UDisks2.{name}");
        let properties = properties.into_iter();
        (
            OwnedInterfaceName::try_from(name).unwrap(),
            properties
                .map(|(name, value)| (name.to_owned(), value))
                .collect::<Properties>(),
        )
    };
    let block = interface(
        "Block",
        vec![
            ("Drive", value(path("/drives/one").into())),
            ("CryptoBackingDevice", value(path("/").into())),
            ("IdLabel", value("Photos".into())),
            ("Size", value(1_000_u64.into())),
            ("HintSystem", value(true.into())),
        ],
    );
    let folders = vec![b"/media/My Photos\0".to_vec()];
    let filesystem = interface("Filesystem", vec![("MountPoints", value(folders.into()))]);
    let drive = interface("Drive", vec![("Ejectable", value(true.into()))]);
    let managed: ManagedObjects = [
        (
            OwnedObjectPath::from(path("/block/one")),
            [block, filesystem].into(),
        ),
        (OwnedObjectPath::from(path("/drives/one")), [drive].into()),
    ]
    .into();

    let objects = Objects::read(&managed);
    let block = &objects.blocks["/block/one"];
    assert_eq!(block.content, files(&["/media/My Photos"]));
    assert_eq!(block.drive.as_deref(), Some("/drives/one"));
    assert_eq!(block.backing, None);
    assert_eq!((block.name.as_str(), block.size), ("Photos", 1_000));
    assert!(block.internal && !block.hidden);
    assert_eq!(objects.drives["/drives/one"], Farewell::Eject);
}
