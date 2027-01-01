//! Finds the graphics card that the engine can draw with.
//!
//! WebKit takes the first one it finds and breaks down on the driver of NVIDIA. Most
//! computers with such a card have another one beside it. Without any, the processor draws.

use std::fs;
use std::path::Path;

/// The variable that tells the engine.
pub(super) fn environment() -> (&'static str, String) {
    usable(Path::new("/sys/class/drm")).map_or_else(
        || ("LIBGL_ALWAYS_SOFTWARE", "1".into()),
        |card| ("WPE_DRM_DEVICE", format!("/dev/dri/{card}")),
    )
}

fn usable(cards: &Path) -> Option<String> {
    let names = fs::read_dir(cards).ok()?.filter_map(Result::ok);
    let names = names.filter_map(|entry| entry.file_name().into_string().ok());
    let mut names: Vec<_> = names.filter(|it| it.starts_with("renderD")).collect();
    names.sort();
    names.into_iter().find(|name| {
        let driver = fs::read_link(cards.join(name).join("device/driver"));
        driver.is_ok_and(|driver| !driver.ends_with("nvidia"))
    })
}

#[cfg(test)]
#[allow(
    clippy::disallowed_methods,
    reason = "it writes only into a temporary folder"
)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn the_card_of_nvidia_is_left_out() {
        let place = tempfile::tempdir().unwrap();
        for (card, driver) in [("renderD128", "nvidia"), ("renderD129", "amdgpu")] {
            fs::create_dir_all(place.path().join(card).join("device")).unwrap();
            symlink(driver, place.path().join(card).join("device/driver")).unwrap();
        }
        assert_eq!(usable(place.path()).as_deref(), Some("renderD129"));
        assert_eq!(usable(&place.path().join("renderD128")), None);
    }
}
