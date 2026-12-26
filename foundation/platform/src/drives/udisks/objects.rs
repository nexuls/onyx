//! What `UDisks2` knows about the drives, and what follows from it.
//!
//! Every partition is a *block*. One with a file system can be mounted. One that is
//! encrypted has another block for its content while it is unlocked. Several blocks
//! can be on one *drive*, which is what gets unplugged.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};

use onyx_core::{ByteSize, Device, DormantVolume, Lock, Release, Volume, VolumeKind};
use zbus::fdo::ManagedObjects;
use zbus::{Array, ObjectPath, OwnedVariant};

type Properties = HashMap<String, OwnedVariant>;

/// How a block is used.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Content {
    /// It has files, mounted at these places, or at none.
    Files(Vec<PathBuf>),
    /// It is encrypted. The block with its content, if it is unlocked.
    Encrypted(Option<String>),
    /// Swap, a table of partitions, and whatever else has no files.
    Other,
}

/// One partition, or what is inside of an encrypted one.
#[derive(Debug)]
pub(super) struct Block {
    pub(super) content: Content,
    /// The drive it is on, if it is on one that can be unplugged or is known.
    pub(super) drive: Option<String>,
    /// The encrypted block that this is the content of.
    pub(super) backing: Option<String>,
    pub(super) name: String,
    pub(super) size: u64,
    /// The system, or its administrator, does not want it to be shown.
    pub(super) hidden: bool,
    /// Built into the computer.
    pub(super) internal: bool,
}

/// How a drive is taken away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Farewell {
    PowerOff,
    Eject,
    /// It only has to be unmounted.
    Nothing,
}

/// One call to the service, with the object it is for.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Unmount(String),
    Lock(String),
    Eject(String),
    PowerOff(String),
}

/// Everything at one moment, by the names of the service.
#[derive(Debug, Default)]
pub(super) struct Objects {
    pub(super) blocks: BTreeMap<String, Block>,
    pub(super) drives: BTreeMap<String, Farewell>,
}

impl Objects {
    pub(super) fn read(objects: &ManagedObjects) -> Self {
        let mut found = Self::default();
        for (path, interfaces) in objects {
            let interface = |name: &str| {
                let mut all = interfaces.iter();
                all.find(|(interface, _)| {
                    let known = interface.as_str().strip_prefix("org.freedesktop.UDisks2.");
                    known == Some(name)
                })
                .map(|(_, properties)| properties)
            };
            if let Some(block) = interface("Block") {
                let content = if let Some(files) = interface("Filesystem") {
                    Content::Files(mount_points(files))
                } else if let Some(encrypted) = interface("Encrypted") {
                    Content::Encrypted(object(encrypted, "CleartextDevice"))
                } else {
                    Content::Other
                };
                found
                    .blocks
                    .insert(path.to_string(), Block::read(block, content));
            }
            if let Some(drive) = interface("Drive") {
                let farewell = if flag(drive, "CanPowerOff") {
                    Farewell::PowerOff
                } else if flag(drive, "Ejectable") {
                    Farewell::Eject
                } else {
                    Farewell::Nothing
                };
                found.drives.insert(path.to_string(), farewell);
            }
        }
        found
    }

    /// The block on the drive itself. What is inside of an encrypted one is not.
    fn base<'a>(&'a self, block: &'a Block) -> &'a Block {
        let backing = block.backing.as_ref();
        backing
            .and_then(|name| self.blocks.get(name))
            .unwrap_or(block)
    }

    /// What is there, has files, and shows them nowhere.
    pub(super) fn dormant(&self) -> Vec<DormantVolume> {
        let dormant = self.blocks.iter().filter_map(|(path, block)| {
            let lock = match &block.content {
                Content::Files(folders) if folders.is_empty() => Lock::Open,
                Content::Encrypted(None) => Lock::Locked,
                Content::Files(_) | Content::Encrypted(Some(_)) | Content::Other => return None,
            };
            let base = self.base(block);
            let size = ByteSize::new(block.size);
            (!block.hidden && !base.hidden).then(|| DormantVolume {
                name: if block.name.is_empty() {
                    "Unnamed drive".to_owned()
                } else {
                    block.name.clone()
                },
                device: Device::named(path),
                kind: if base.internal {
                    VolumeKind::Internal
                } else {
                    VolumeKind::Removable
                },
                size,
                lock,
            })
        });
        let mut dormant: Vec<_> = dormant.collect();
        let last = |volume: &DormantVolume| volume.kind == VolumeKind::Removable;
        dormant.sort_by(|a, b| (last(a), &a.name).cmp(&(last(b), &b.name)));
        dormant
    }

    /// How a mounted volume can be taken away. Never one that `home` is on, and never a
    /// device that the system or `home` is on.
    pub(super) fn release(&self, volume: &Volume, home: Option<&Path>) -> Release {
        let needed = |folders: &[PathBuf]| {
            folders.iter().any(|folder| {
                folder.parent().is_none() || home.is_some_and(|home| home.starts_with(folder))
            })
        };
        let folder = volume.folder.as_path();
        let found = self.blocks.iter().find_map(|(path, block)| {
            let Content::Files(folders) = &block.content else {
                return None;
            };
            let here = folders.iter().any(|known| known == folder);
            here.then_some((path, block, folders))
        });
        let Some((path, block, folders)) = found.filter(|(.., folders)| !needed(folders)) else {
            return Release::Never;
        };
        let base = self.base(block);
        match &base.drive {
            Some(drive) if !base.internal => {
                let mut there = self.on(drive);
                let essential = there.any(|(_, block)| match &block.content {
                    Content::Files(folders) => needed(folders),
                    Content::Encrypted(_) | Content::Other => false,
                });
                debug_assert!(!folders.is_empty(), "it was found by its folder");
                if essential {
                    Release::Never
                } else {
                    Release::Eject(Device::named(drive))
                }
            }
            Some(_) | None => Release::Unmount(Device::named(path)),
        }
    }

    /// Every block of a drive, and what is inside of the encrypted ones.
    fn on<'a>(&'a self, drive: &'a str) -> impl Iterator<Item = (&'a String, &'a Block)> {
        let blocks = self.blocks.iter();
        blocks.filter(move |(_, block)| self.base(block).drive.as_deref() == Some(drive))
    }

    /// What to call, one after the other. `None` when it is no longer there.
    pub(super) fn steps(&self, release: &Release) -> Option<Vec<Step>> {
        match release {
            Release::Never => Some(Vec::new()),
            Release::Unmount(device) => {
                let block = self.blocks.get(device.name())?;
                let mut steps = unmount(device.name(), block);
                steps.extend(block.backing.clone().map(Step::Lock));
                Some(steps)
            }
            Release::Eject(device) => {
                let farewell = self.drives.get(device.name())?;
                let there: Vec<_> = self.on(device.name()).collect();
                let files = there.iter().flat_map(|(path, block)| unmount(path, block));
                let mut steps: Vec<_> = files.collect();
                // Only when nothing is mounted any more.
                steps.extend(there.iter().filter_map(|(path, block)| {
                    let unlocked = matches!(block.content, Content::Encrypted(Some(_)));
                    unlocked.then(|| Step::Lock((*path).clone()))
                }));
                let drive = device.name().to_owned();
                match farewell {
                    Farewell::PowerOff => steps.push(Step::PowerOff(drive)),
                    Farewell::Eject => steps.push(Step::Eject(drive)),
                    Farewell::Nothing => {}
                }
                Some(steps)
            }
        }
    }
}

/// One call takes away one mount.
fn unmount(path: &str, block: &Block) -> Vec<Step> {
    let times = match &block.content {
        Content::Files(folders) => folders.len(),
        Content::Encrypted(_) | Content::Other => 0,
    };
    (0..times).map(|_| Step::Unmount(path.to_owned())).collect()
}

impl Block {
    fn read(properties: &Properties, content: Content) -> Self {
        let text = |name| {
            let text = properties
                .get(name)
                .and_then(|value| <&str>::try_from(value).ok());
            text.unwrap_or_default().trim().to_owned()
        };
        let hint = text("HintName");
        let size = properties
            .get("Size")
            .and_then(|size| u64::try_from(size).ok());
        Self {
            content,
            drive: object(properties, "Drive"),
            backing: object(properties, "CryptoBackingDevice"),
            name: if hint.is_empty() {
                text("IdLabel")
            } else {
                hint
            },
            size: size.unwrap_or_default(),
            hidden: flag(properties, "HintIgnore"),
            internal: flag(properties, "HintSystem"),
        }
    }
}

fn flag(properties: &Properties, name: &str) -> bool {
    let value = properties
        .get(name)
        .and_then(|value| bool::try_from(value).ok());
    value.unwrap_or(false)
}

/// The service writes `/` for none.
fn object(properties: &Properties, name: &str) -> Option<String> {
    let path = <&ObjectPath<'_>>::try_from(properties.get(name)?).ok()?;
    (path.as_str() != "/").then(|| path.to_string())
}

/// Lists of bytes, each with a zero at its end.
fn mount_points(properties: &Properties) -> Vec<PathBuf> {
    let points = properties.get("MountPoints");
    let points = points.and_then(|points| <&Array<'_>>::try_from(points).ok());
    let points = points.into_iter().flat_map(|points| points.iter());
    points
        .filter_map(|point| {
            let bytes = <&Array<'_>>::try_from(point).ok()?;
            let bytes = bytes.iter().filter_map(|byte| u8::try_from(byte).ok());
            let bytes: Vec<u8> = bytes.take_while(|&byte| byte != 0).collect();
            (!bytes.is_empty()).then(|| PathBuf::from(OsString::from_vec(bytes)))
        })
        .collect()
}

#[cfg(test)]
mod tests;
