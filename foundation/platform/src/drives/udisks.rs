//! [`UDisks`]: asks the service of the desktops, over D-Bus.
//!
//! Every question opens its own connection. That costs a millisecond, and nothing has
//! to be kept alive or found again after the service was restarted.

use std::collections::HashMap;
use std::time::Duration;

use onyx_core::{AbsPath, Device, DormantVolume, Release, Volume, VolumeKind};
use zbus::connection::Builder;
use zbus::fdo::{ManagedObjects, ObjectManagerProxy};
use zbus::{Connection, DynamicType, OwnedObjectPath, Variant};

use self::objects::{Content, Objects, Step};
use super::{DriveError, DriveService, Passphrase};

mod objects;
mod signals;

pub(crate) use signals::Signals;

const SERVICE: &str = "org.freedesktop.UDisks2";
const ROOT: &str = "/org/freedesktop/UDisks2";

/// Listing needs no answer from the user, so more than this means that it hangs.
const PATIENCE: Duration = Duration::from_secs(5);

/// No choices. The service then does what is usual.
type Options<'a> = HashMap<&'a str, Variant<'a>>;

/// Drives through `UDisks2`.
#[derive(Clone, Copy, Debug)]
pub(super) struct UDisks;

impl DriveService for UDisks {
    fn survey(&self, mounted: &mut [Volume]) -> Vec<DormantVolume> {
        let objects = match zbus::block_on(objects()) {
            Ok(objects) => objects,
            Err(error) => {
                // Usual where it is not installed, and asked again and again.
                log::debug!("only mounted drives are listed: {error}");
                return Vec::new();
            }
        };
        let home = crate::home_folder();
        for volume in mounted {
            volume.release = objects.release(volume, home.as_ref().map(AbsPath::as_path));
            // The list of mounts can only guess from the folder.
            if matches!(volume.release, Release::Eject(_)) {
                volume.kind = VolumeKind::Removable;
            }
        }
        objects.dormant()
    }

    fn mount(&self, device: &Device) -> Result<AbsPath, DriveError> {
        zbus::block_on(mount(device.name()))
    }

    fn unlock(&self, device: &Device, passphrase: &Passphrase) -> Result<AbsPath, DriveError> {
        zbus::block_on(async {
            let content = match state(device.name()).await? {
                // Somebody was faster.
                Content::Encrypted(Some(content)) => content,
                Content::Encrypted(None) => {
                    let options = Options::new();
                    let body = (passphrase.reveal(), options);
                    let reply = call(device.name(), "Encrypted", "Unlock", &body).await;
                    let reply = reply.map_err(|error| unlocking(&error))?;
                    let content: OwnedObjectPath = reply
                        .body()
                        .deserialize()
                        .map_err(|error| refused(&error))?;
                    content.to_string()
                }
                Content::Files(_) | Content::Other => return Err(DriveError::Gone),
            };
            mount(&content).await
        })
    }

    fn release(&self, release: &Release) -> Result<(), DriveError> {
        zbus::block_on(async {
            let objects = objects().await.map_err(|error| refused(&error))?;
            for step in objects.steps(release).ok_or(DriveError::Gone)? {
                let (path, interface, method) = match &step {
                    Step::Unmount(path) => (path, "Filesystem", "Unmount"),
                    Step::Lock(path) => (path, "Encrypted", "Lock"),
                    Step::Eject(path) => (path, "Drive", "Eject"),
                    Step::PowerOff(path) => (path, "Drive", "PowerOff"),
                };
                let done = call(path, interface, method, &(Options::new(),)).await;
                done.map_err(|error| refused(&error))?;
            }
            Ok(())
        })
    }
}

async fn objects() -> zbus::Result<Objects> {
    let bus = Builder::system().method_timeout(PATIENCE).build().await?;
    let manager = ObjectManagerProxy::builder(&bus);
    let manager = manager.destination(SERVICE).path(ROOT).build().await?;
    let found: ManagedObjects = manager.get_managed_objects().await?;
    Ok(Objects::read(&found))
}

/// What a block holds at the moment.
async fn state(path: &str) -> Result<Content, DriveError> {
    let mut objects = objects().await.map_err(|error| refused(&error))?;
    let block = objects.blocks.remove(path).ok_or(DriveError::Gone)?;
    Ok(block.content)
}

async fn mount(path: &str) -> Result<AbsPath, DriveError> {
    let folder = match state(path).await? {
        Content::Files(folders) => folders.into_iter().next(),
        Content::Encrypted(_) | Content::Other => return Err(DriveError::Gone),
    };
    let folder = if let Some(folder) = folder {
        folder
    } else {
        let reply = call(path, "Filesystem", "Mount", &(Options::new(),)).await;
        let reply = reply.map_err(|error| refused(&error))?;
        let folder: String = reply
            .body()
            .deserialize()
            .map_err(|error| refused(&error))?;
        folder.into()
    };
    AbsPath::parse(folder).map_err(|error| DriveError::Refused(error.to_string()))
}

/// Without a time limit, because the user may be typing a password.
async fn call<B>(path: &str, interface: &str, method: &str, body: &B) -> zbus::Result<zbus::Message>
where
    B: zbus::export::serde::Serialize + DynamicType,
{
    let bus = Connection::system().await?;
    let interface = format!("{SERVICE}.{interface}");
    bus.call_method(Some(SERVICE), path, Some(interface.as_str()), method, body)
        .await
}

/// What the service means by its error.
fn refused(error: &zbus::Error) -> DriveError {
    let zbus::Error::MethodError(name, words, _) = error else {
        return DriveError::Refused(error.to_string());
    };
    named(name.as_str(), words.as_deref().unwrap_or_default())
}

fn named(name: &str, words: &str) -> DriveError {
    match name.strip_prefix("org.freedesktop.UDisks2.Error.") {
        Some("DeviceBusy") => DriveError::Busy,
        Some("NotAuthorizedDismissed") => DriveError::Cancelled,
        Some("NotAuthorized" | "NotAuthorizedCanObtain") => DriveError::NotAllowed,
        None if name == "org.freedesktop.DBus.Error.UnknownObject" => DriveError::Gone,
        None if name == "org.freedesktop.DBus.Error.ServiceUnknown" => DriveError::NotOffered,
        Some(_) | None => DriveError::Refused(words.to_owned()),
    }
}

/// The service has no error of its own for a wrong passphrase, only the words of the
/// library below it.
fn unlocking(error: &zbus::Error) -> DriveError {
    let refused = refused(error);
    match &refused {
        DriveError::Refused(words) if is_wrong_passphrase(words) => DriveError::WrongPassphrase,
        DriveError::NotOffered
        | DriveError::Gone
        | DriveError::Busy
        | DriveError::NotAllowed
        | DriveError::Cancelled
        | DriveError::WrongPassphrase
        | DriveError::Refused(_) => refused,
    }
}

fn is_wrong_passphrase(words: &str) -> bool {
    [
        "Operation not permitted",
        "ncorrect passphrase",
        "No key available",
    ]
    .iter()
    .any(|known| words.contains(known))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_of_the_service_have_a_meaning() {
        let ours = |name: &str| named(&format!("{SERVICE}.Error.{name}"), "words");
        assert!(matches!(ours("DeviceBusy"), DriveError::Busy));
        assert!(matches!(
            ours("NotAuthorizedDismissed"),
            DriveError::Cancelled
        ));
        assert!(matches!(
            ours("NotAuthorizedCanObtain"),
            DriveError::NotAllowed
        ));
        assert!(matches!(ours("Failed"), DriveError::Refused(words) if words == "words"));
        let missing = named("org.freedesktop.DBus.Error.ServiceUnknown", "");
        assert!(matches!(missing, DriveError::NotOffered));
    }

    #[test]
    fn a_wrong_passphrase_is_told_from_other_trouble() {
        let wrong = "Error unlocking /dev/sdb1: Failed to activate device: Operation not permitted";
        assert!(is_wrong_passphrase(wrong));
        assert!(!is_wrong_passphrase(
            "Error unlocking /dev/sdb1: No such device"
        ));
    }
}
