//! The sidebar, the places in it, and what is around the files.

use std::rc::Rc;

use gpui_kit::App;
use onyx_places::Shown;
use onyx_settings::General;

use super::Section;
use crate::settings::choices::{Choices, Shared, at, switch};
use crate::settings::setting::Setting;
use crate::settings::{SettingsEvent, SettingsView};

pub(super) fn sections(view: &SettingsView, cx: &App) -> Vec<Section> {
    let general = Choices::<General, _>::of(Shared, cx);
    let shown = Choices::<Shown, _>::of(Shared, cx);
    let (this, is_open) = (view.this.clone(), view.memory.read(cx).sidebar().is_open());
    // The window owns the sidebar, since it slides.
    let toggle: crate::settings::setting::Reset = Rc::new(move |_, cx| {
        let _ = this.update(cx, |_, cx| cx.emit(SettingsEvent::SidebarToggled));
    });
    let again = Rc::clone(&toggle);
    let sidebar = Setting::new("Show the sidebar", move || {
        let toggle = Rc::new(move |_, window: &mut _, cx: &mut _| toggle(window, cx));
        switch("Show the sidebar", is_open, toggle)
    });
    vec![
        Section::new(
            "Window",
            vec![
                sidebar.reset((!is_open).then_some(again)),
                general
                    .switch("Show status bars", at!(status_bars))
                    .about("The line below the files, with what is chosen and the branch."),
            ],
        ),
        Section::new(
            "Places in the sidebar",
            vec![
                shown.switch("Home", at!(home)),
                shown.switch("Desktop", at!(desktop)),
                shown.switch("Documents", at!(documents)),
                shown.switch("Downloads", at!(downloads)),
                shown.switch("Music", at!(music)),
                shown.switch("Pictures", at!(pictures)),
                shown.switch("Videos", at!(videos)),
                shown.switch("Trash", at!(trash)),
                shown
                    .switch("Drives", at!(drives))
                    .words("disks volumes usb"),
                shown
                    .switch("Drives that are not mounted", at!(dormant))
                    .words("disks volumes unmounted"),
                shown
                    .switch("Network drives", at!(network))
                    .words("servers shares nas"),
            ],
        )
        .about("Folders that you pinned are always there."),
        Section::new(
            "At the bottom of the sidebar",
            vec![
                general
                    .switch("What is going on", at!(foot_activity))
                    .about("Files that are copied, and what is playing.")
                    .words("footer progress music activity"),
                general
                    .switch("Free space", at!(foot_space))
                    .about("Of the drive with the folder on screen.")
                    .words("footer disk storage"),
                general
                    .switch("Button for Git insight", at!(foot_insight))
                    .about("Only where the folder is in a repository.")
                    .words("footer statistics contributors"),
                general
                    .switch("Button for light and dark", at!(foot_brightness))
                    .words("footer theme"),
                general
                    .switch("Button for keyboard shortcuts", at!(foot_keys))
                    .words("footer"),
            ],
        ),
    ]
}
