//! The settings that every view reads where it needs them, and that the dialog changes.
//!
//! The slices define them without knowing of files. Here each kind is read once at the
//! start and written after each change, whoever made it. [`KINDS`] is the only list of them.

use std::sync::Arc;

use gpui_kit::App;
use onyx_core::AbsPath;
use onyx_fs::Stored;
use onyx_settings::{Bundle, General, KeyChoices};
use onyx_ui::{ActiveSettings as _, change_settings, follow_settings_everywhere};

use super::kept::Kept;

/// Writes at once what still waits.
pub(super) type Writer = Arc<dyn Fn() + Send + Sync>;

/// Settings that were read, and are not in use yet.
pub(super) type Unshared = Box<dyn FnOnce(&mut App) -> Writer + Send>;

/// What can be done with one kind of settings without knowing it.
pub(crate) struct Kind {
    read: fn(Option<&AbsPath>) -> Unshared,
    /// Puts those in use into the bundle.
    pub(crate) pack: fn(&mut Bundle, &App),
    /// Uses those of the bundle, if it has any.
    pub(crate) unpack: fn(&Bundle, &mut App),
    /// Uses the usual ones.
    pub(crate) reset: fn(&mut App),
}

pub(crate) const KINDS: [Kind; 14] = [
    kind::<General>(),
    kind::<KeyChoices>(),
    kind::<onyx_browse::Habits>(),
    kind::<onyx_places::Shown>(),
    kind::<onyx_preview::Settings>(),
    kind::<onyx_editor::Settings>(),
    kind::<onyx_guests::Settings>(),
    kind::<onyx_terminal::Settings>(),
    kind::<onyx_player::Habits>(),
    kind::<onyx_git::Looks>(),
    kind::<onyx_geode::Settings>(),
    kind::<onyx_transfer::Settings>(),
    kind::<onyx_updates::Settings>(),
    kind::<onyx_web::Settings>(),
];

/// Reads all of them. Blocks.
pub(super) fn read(folder: Option<&AbsPath>) -> Vec<Unshared> {
    KINDS.iter().map(|kind| (kind.read)(folder)).collect()
}

const fn kind<S: Stored + Clone + PartialEq + Send + 'static>() -> Kind {
    Kind {
        read: |folder| {
            let kept = Kept::<S>::read(folder);
            Box::new(|cx| share(kept, cx))
        },
        pack: |bundle, cx| bundle.insert(&cx.settings::<S>()),
        unpack: |bundle, cx| {
            if let Some(settings) = bundle.get::<S>() {
                change_settings(cx, |now| *now = settings);
            }
        },
        reset: |cx| change_settings(cx, |now| *now = S::default()),
    }
}

fn share<S: Stored + Clone + PartialEq + Send + 'static>(
    mut kept: Kept<S>,
    cx: &mut App,
) -> Writer {
    change_settings(cx, |now| *now = kept.now.clone());
    let writer = Arc::new(kept.writer());
    follow_settings_everywhere::<S>(cx, move |settings, cx| kept.change(settings, cx)).detach();
    writer
}
