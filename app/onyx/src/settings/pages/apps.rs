//! What Onyx is for the desktop, and the types of files that Onyx could show, but another
//! app opens.

use gpui_kit::div;

use super::Section;
use crate::settings::SettingsView;
use crate::settings::asking::button;
use crate::settings::roles;
use crate::settings::setting::Setting;

pub(super) fn sections(view: &SettingsView) -> Vec<Section> {
    let elsewhere = view.apps.elsewhere();
    let mut rows: Vec<_> = elsewhere
        .names()
        .map(|name| {
            let (apps, memory) = (view.apps.clone(), view.memory.clone());
            let name = name.to_owned();
            Setting::new(name.clone(), move || {
                button("Open in Onyx", move |_, cx| {
                    apps.take_back(&name);
                    let elsewhere = apps.elsewhere();
                    memory.update(cx, |memory, cx| memory.remember_apps(elsewhere, cx));
                })
            })
        })
        .collect();
    if rows.is_empty() {
        rows.push(Setting::new("Onyx opens every file that it can show", div));
    }
    let types = Section::new("Opened by other apps", rows)
        .about("To add a type, choose “Open with” in the menu of a file.");
    roles::section(view).into_iter().chain([types]).collect()
}
