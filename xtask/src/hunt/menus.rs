//! Closes the menus of the system on Windows.
//!
//! A right click into a text shows such a menu there. Until somebody chooses or clicks
//! elsewhere, the main thread of the app waits for it and the driver gets no answer. That
//! is how Windows works, and not a frozen app. The driver cannot reach these menus.

use std::process::Command;
use std::time::Duration;

/// Without an answer for this long, it is worth looking for one.
pub(super) const LOOK_AFTER: Duration = Duration::from_secs(3);

const SCRIPT: &str = include_str!("menus.ps1");

/// Closes the menu of this process. Whether that helped is seen by its next answer.
pub(super) fn close(id: u32) {
    if !cfg!(windows) {
        return;
    }
    let output = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"])
        .arg(format!("& {{ {SCRIPT}\n}} -Id {id}"))
        .output();
    match output {
        Ok(output) if output.status.success() => {
            let said = String::from_utf8_lossy(&output.stdout);
            println!("  no answer yet, menu of the system: {}", said.trim());
        }
        Ok(output) => {
            let error = String::from_utf8_lossy(&output.stderr);
            println!("  could not look for a menu: {}", error.trim());
        }
        Err(error) => println!("  could not look for a menu: {error}"),
    }
}
