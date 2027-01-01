//! The sidebar, the places in it, and what is around the files.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{App, div};
use onyx_places::Shown;
use onyx_settings::General;
use onyx_ui::ActiveSettings as _;
use onyx_ui::tokens::space;

use super::Section;
use crate::settings::choices::{Choices, Shared, at, switch};
use crate::settings::setting::Setting;
use crate::settings::shelves::Shelves;
use crate::settings::{SettingsEvent, SettingsView};

/// What people may look for to find the buttons.
const TOOLS: &str = "footer hide toolbar tools menu order terminal join presentation git insight view \
    disk usage space history folder file undo redo trash tab split preview light dark theme shortcuts";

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
            ],
        ),
        tools(&general, cx),
    ]
}

/// The buttons, and whether Geode has the same.
fn tools(general: &Choices<General, Shared>, cx: &App) -> Section {
    let in_onyx = general.custom("In Onyx", at!(onyx_tools), |tools, choose| {
        Shelves::new("Onyx", tools, choose)
    });
    let same = general.custom("In Geode", at!(same_tools), |same, choose| {
        let words = div().text_sm().child("Same as in Onyx");
        let switch = switch("Same buttons in Geode as in Onyx", same, choose);
        div()
            .flex()
            .items_center()
            .gap(space::SMALL)
            .child(words)
            .child(switch)
    });
    let mut rows = vec![in_onyx.words(TOOLS).wide(), same.words(TOOLS)];
    if !cx.settings::<General>().same_tools {
        let own = general.custom("Buttons of Geode", at!(geode_tools), |tools, choose| {
            Shelves::new("Geode", tools, choose)
        });
        rows.push(own.words(TOOLS).wide());
    }
    Section::new("Buttons at the bottom of the sidebar", rows).about(
        "Drag them into your order, or into another box. A click or Enter puts one into the \
         next box, and Alt with the arrows changes the order. Those that have no room go into \
         the menu. Those for git are only there in a repository.",
    )
}
