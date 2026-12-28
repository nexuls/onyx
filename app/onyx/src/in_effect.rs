//! Settings that act on the whole process, and so are followed by no view.

use gpui_kit::App;
use gpui_kit::base::{ReduceMotionPreference, set_reduce_motion_preference};
use onyx_settings::{General, KeyChoices, Motion};
use onyx_ui::{ActiveSettings as _, SmoothScrolling, change_settings, follow_settings_everywhere};

use crate::{keys, log_lines, thumbnails};

/// Puts them into effect, now and after each change.
pub(crate) fn init(cx: &mut App) {
    let general = cx.settings::<General>();
    use_general(&general, cx);
    let mut before = general;
    follow_settings_everywhere::<General>(cx, move |general, cx| {
        if general != before {
            use_general(&general, cx);
            before = general;
        }
    })
    .detach();
    cx.settings::<onyx_preview::Settings>().use_limits();
    follow_settings_everywhere::<onyx_preview::Settings>(cx, |preview, cx| {
        preview.use_limits();
        thumbnails::choose(preview.thumbnails, cx);
    })
    .detach();
    keys::choose(&cx.settings(), cx);
    follow_settings_everywhere::<KeyChoices>(cx, |choices, cx| keys::choose(&choices, cx)).detach();
}

fn use_general(general: &General, cx: &mut App) {
    log_lines::set_detailed(general.detailed_log);
    general.wording().use_now();
    let motion = match general.motion {
        Motion::System => ReduceMotionPreference::System,
        Motion::On => ReduceMotionPreference::Allow,
        Motion::Off => ReduceMotionPreference::Reduce,
    };
    set_reduce_motion_preference(motion, cx);
    change_settings(cx, |smooth: &mut SmoothScrolling| {
        smooth.0 = general.smooth_wheel;
    });
}
