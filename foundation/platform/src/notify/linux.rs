//! Speaks to the notification service that every Linux desktop has.

use std::collections::HashMap;
use std::time::Duration;

use zbus::Variant;
use zbus::connection::Builder;

/// Nobody should wait for a desktop that does not answer.
const PATIENCE: Duration = Duration::from_secs(5);
/// The desktop decides how long it is shown.
const USUAL_TIME: i32 = -1;

pub(super) async fn notify(title: &str) -> zbus::Result<()> {
    let connection = Builder::session().method_timeout(PATIENCE).build().await?;
    let name = "org.freedesktop.Notifications";
    let replaces_none = 0_u32;
    let no_actions: [&str; 0] = [];
    let hints = HashMap::from([("desktop-entry", Variant::from("onyx"))]);
    let text = "";
    let what = (
        "Onyx",
        replaces_none,
        "onyx",
        title,
        text,
        &no_actions[..],
        hints,
        USUAL_TIME,
    );
    let reply = connection
        .call_method(
            Some(name),
            "/org/freedesktop/Notifications",
            Some(name),
            "Notify",
            &what,
        )
        .await?;
    let _number: u32 = reply.body().deserialize()?;
    Ok(())
}
