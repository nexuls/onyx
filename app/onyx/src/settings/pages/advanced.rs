//! The files behind the settings, and what helps to find a problem.

use gpui_kit::prelude::*;
use gpui_kit::{App, div};
use onyx_settings::General;
use onyx_ui::components::{Room, word_button};

use super::Section;
use crate::settings::SettingsView;
use crate::settings::asking::button;
use crate::settings::choices::{Choices, Shared, at};
use crate::settings::setting::Setting;

pub(super) fn sections(view: &SettingsView, cx: &App) -> Vec<Section> {
    let all = Choices::<General, _>::of(Shared, cx);
    let [export, import, reset] = [(); 3].map(|()| view.this.clone());
    let is_sure = view.is_sure;
    let files = vec![
        Setting::new("Folder with the settings", || {
            button("Open", |_, cx| {
                if let Some(folder) = onyx_platform::settings_folder() {
                    cx.open_with_system(folder.as_path());
                }
            })
        })
        .words("files directory config"),
        Setting::new("Take the settings along", move || {
            div()
                .flex()
                .gap(onyx_ui::tokens::space::SMALL)
                .child(button("Export…", move |_, cx| {
                    let _ = export.update(cx, SettingsView::export);
                }))
                .child(button("Import…", move |window, cx| {
                    let _ = import.update(cx, |view, cx| view.import(window, cx));
                }))
        })
        .about(
            "In one file. It can name programs that Onyx starts, so import only files that \
             you trust. Allowed repositories and open tabs are not in it.",
        )
        .words("backup sync save load"),
        Setting::new("All settings", move || {
            let title = if is_sure {
                "Yes, reset everything"
            } else {
                "Reset…"
            };
            word_button("reset-everything", title, Room::Bar).on_click(move |_, _, cx| {
                let _ = reset.update(cx, SettingsView::reset_everything);
            })
        })
        .about("Pins, open tabs and remembered films stay.")
        .words("defaults factory restore"),
    ];
    let about = vec![
        Setting::new("Version", || {
            div().text_sm().child(env!("CARGO_PKG_VERSION"))
        })
        .words("about onyx"),
        all.switch("Write more to the log", at!(detailed_log))
            .about("It goes to the terminal that Onyx was started from.")
            .words("debug level verbose"),
    ];
    vec![
        Section::new("Settings files", files),
        Section::new("About Onyx", about),
    ]
}
