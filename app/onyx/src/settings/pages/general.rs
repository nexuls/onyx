//! The start, new tabs, and how dates and sizes are written.

use gpui_kit::App;
use onyx_core::{Clock, DateStyle, Units};
use onyx_settings::{General, NewTab, Start};

use super::Section;
use crate::settings::SettingsView;
use crate::settings::asking::folder;
use crate::settings::choices::{Choices, Shared, at};

pub(super) fn sections(view: &SettingsView, cx: &App) -> Vec<Section> {
    let all = Choices::<General, _>::of(Shared, cx);
    let now: General = onyx_ui::ActiveSettings::settings(cx);
    let starts = [
        (Start::LastSession, "Last session"),
        (Start::Home, "Home"),
        (Start::Folder, "A folder"),
    ];
    let mut start = vec![
        all.one_of("When Onyx starts, open", starts, at!(start))
            .words("startup begin session restore tabs"),
    ];
    if now.start == Start::Folder {
        start.push(folder(&all, "Folder to start in", at!(start_folder), view));
    }
    let tabs = [
        (NewTab::SameFolder, "The same folder"),
        (NewTab::Home, "Home"),
        (NewTab::Folder, "A folder"),
    ];
    start.push(all.one_of("A new tab opens", tabs, at!(new_tab)));
    if now.new_tab == NewTab::Folder {
        start.push(folder(
            &all,
            "Folder for new tabs",
            at!(new_tab_folder),
            view,
        ));
    }
    let shells = Choices::<onyx_terminal::Settings, _>::of(Shared, cx);
    let closing = shells.switch(
        "Ask before closing a tab with a running program",
        at!(asks_before_closing),
    );
    start.push(closing.words("terminal confirm quit"));

    let dates = [
        (DateStyle::InWords, "Today, 14:05"),
        (DateStyle::Short, "27 Feb 2026"),
        (DateStyle::Iso, "2026-02-27"),
    ];
    let clocks = [(Clock::Whole, "24 hours"), (Clock::Halves, "12 hours")];
    let units = [(Units::Decimal, "KB (1000)"), (Units::Binary, "KiB (1024)")];
    vec![
        Section::new("Start and tabs", start),
        Section::new(
            "Dates and sizes",
            vec![
                all.one_of("Dates", dates, at!(dates))
                    .words("format relative iso"),
                all.one_of("Clock", clocks, at!(clock))
                    .words("time format am pm"),
                all.one_of("Sizes", units, at!(units))
                    .about("What one kilobyte is.")
                    .words("units bytes kib mib"),
            ],
        ),
    ]
}
