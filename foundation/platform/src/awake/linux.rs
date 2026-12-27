//! Asks over D-Bus. The older service is answered by KDE, GNOME, XFCE, niri, Hyprland's
//! `hypridle` and others. The portal is the way out of a sandbox.

use std::collections::HashMap;
use std::time::Duration;

use zbus::connection::Builder;
use zbus::{Connection, OwnedObjectPath, Variant};

/// Nobody should wait for a desktop that does not answer.
const PATIENCE: Duration = Duration::from_secs(5);
/// Log out 1, switch user 2, suspend 4, idle 8.
const SUSPEND_AND_IDLE: u32 = 4 | 8;

/// Desktops let go when the connection that has asked is closed.
#[derive(Debug)]
pub(super) struct Hold {
    _connection: Connection,
}

pub(super) async fn hold(reason: &str) -> zbus::Result<Hold> {
    let connection = Builder::session().method_timeout(PATIENCE).build().await?;
    let asked = ask_screen_saver(&connection, reason).await;
    if let Err(error) = asked {
        log::debug!("no screen saver to be asked: {error}");
        ask_portal(&connection, reason).await?;
    }
    Ok(Hold {
        _connection: connection,
    })
}

async fn ask_screen_saver(connection: &Connection, reason: &str) -> zbus::Result<()> {
    let name = "org.freedesktop.ScreenSaver";
    let reply = connection
        .call_method(
            Some(name),
            "/org/freedesktop/ScreenSaver",
            Some(name),
            "Inhibit",
            &("Onyx", reason),
        )
        .await?;
    // The number would let go earlier than the end of the connection does.
    let _cookie: u32 = reply.body().deserialize()?;
    Ok(())
}

async fn ask_portal(connection: &Connection, reason: &str) -> zbus::Result<()> {
    let options = HashMap::from([("reason", Variant::from(reason))]);
    let reply = connection
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Inhibit"),
            "Inhibit",
            &("", SUSPEND_AND_IDLE, options),
        )
        .await?;
    let _request: OwnedObjectPath = reply.body().deserialize()?;
    Ok(())
}
