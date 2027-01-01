//! What draws pages, where they open, and what stays of them.
//!
//! The engine has a line for each that there is. Only what this computer has can be chosen,
//! and one can be downloaded if the user has no browser that could work for Onyx.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Entity, div};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveSettings as _, MenuCommands as _, change_settings, menu_row};
use onyx_web::{Available, Choice, Download, LinksOpen, PagesOpen, Search, Settings};
use onyx_web_ui::{Fetching, WebModel};

use super::Section;
use crate::settings::SettingsView;
use crate::settings::asking::button;
use crate::settings::choices::{Choices, Shared, at};
use crate::settings::inputs::field;
use crate::settings::setting::{Reset, Setting};

pub(super) fn sections(view: &SettingsView, cx: &App) -> Vec<Section> {
    let all = Choices::<Settings, _>::of(Shared, cx);
    let pages = [
        (PagesOpen::Editor, "Editor"),
        (PagesOpen::Browser, "Browser"),
    ];
    let links = [
        (LinksOpen::UsersBrowser, "Default browser"),
        (LinksOpen::Onyx, "Onyx"),
    ];
    let start = view.inputs.start_page.clone();
    vec![
        Section::new("Engine", engines(view, cx)).about(
            "What draws pages in the tabs of Onyx. It starts with the first page and ends a \
             minute after the last.",
        ),
        Section::new(
            "Opening",
            vec![
                all.one_of("HTML files open in", pages, at!(pages))
                    .about("A button above the file leads from one to the other.")
                    .words("pages default htm xhtml source"),
                all.one_of("Links in texts open in", links, at!(links))
                    .about("For example those of a Markdown page.")
                    .words("urls addresses"),
                all.custom("New tabs show", at!(start_page), move |_, _| {
                    field(&start, "New tabs show")
                })
                .about("An address. Empty for nothing.")
                .words("start page home homepage"),
                all.custom("Search with", at!(search), |now, choose| {
                    word_button("search-with", now.name(), Room::Bar)
                        .dropdown_caret(true)
                        .dropdown_menu(move |menu, _, _| {
                            Search::ALL.into_iter().fold(menu, |menu, search| {
                                let choose = Rc::clone(&choose);
                                let row = menu_row(search.name(), IconName::Search);
                                let row = row.checked(search == now);
                                menu.row(
                                    row.on_click(move |_, window, cx| choose(search, window, cx)),
                                )
                            })
                        })
                })
                .about("For words in the address field that are no address.")
                .words("duckduckgo google bing brave ecosia startpage"),
            ],
        ),
        Section::new(
            "Privacy",
            vec![
                all.switch("Stay logged in to websites", at!(keeps_logins))
                    .about("Otherwise they have forgotten you when their tab is closed.")
                    .words("cookies private incognito"),
                clearing(view),
            ],
        ),
    ]
}

/// A line for each engine.
fn engines(view: &SettingsView, cx: &App) -> Vec<Setting> {
    let now = cx.settings::<Settings>().engine;
    let web = view.web.read(cx);
    let none = Available::default();
    let here = web.available().unwrap_or(&none);
    let mut choices = Vec::new();
    if cfg!(target_os = "linux") {
        choices.push(Choice::WebKit);
    }
    choices.extend(here.browsers.iter().map(|it| Choice::from(*it)));
    let has_own = here.downloaded.is_some();
    if has_own || (here.can_download && here.browsers.is_empty()) {
        choices.push(Choice::Downloaded);
    }
    choices.push(Choice::UsersBrowser);
    // One that is gone is still the chosen one.
    if !choices.contains(&now) {
        choices.insert(0, now);
    }
    let lines = choices.into_iter().map(|choice| {
        let is_here = here.has(choice);
        let about = about(choice, here, web.fetching());
        let model = view.web.clone();
        let fetching = web.fetching().clone();
        let line = Setting::new(choice.name(), move || {
            controls(choice, now, is_here, &fetching, &model)
        });
        let is_changed = choice == now && now != Choice::default();
        let reset = is_changed.then(|| {
            Rc::new(|_: &mut _, cx: &mut App| {
                change_settings::<Settings>(cx, |it| it.engine = Choice::default());
            }) as Reset
        });
        line.about(about).words("engine browser").reset(reset)
    });
    lines.collect()
}

fn about(choice: Choice, here: &Available, fetching: &Fetching) -> String {
    match choice {
        Choice::WebKit if here.webkit => {
            "From your system. The lightest and smoothest, but a few websites want more.".into()
        }
        Choice::WebKit => "Not installed. It is in the package wpewebkit of your system.".into(),
        Choice::UsersBrowser => {
            "Nothing is drawn in Onyx. Pages open in the browser of your system.".into()
        }
        Choice::Downloaded => match (fetching, &here.downloaded) {
            (Fetching::Loading(size), _) => format!("{size} of about {} loaded.", Download::ABOUT),
            (Fetching::Failed(why), _) => why.to_string(),
            (Fetching::Newest, Some(version)) => format!("Version {version}, the newest."),
            (Fetching::Nothing, Some(version)) => format!("Version {version}. Only for Onyx."),
            (Fetching::Nothing | Fetching::Newest, None) => format!(
                "Chromium without a window of its own, from Google. Only for Onyx, and about \
                 {} to load.",
                Download::ABOUT
            ),
        },
        Choice::Chromium | Choice::Chrome | Choice::Brave | Choice::Edge | Choice::Vivaldi => {
            if here.has(choice) {
                "Yours, without your profile. Nearly every website works, and it needs more \
                 memory."
                    .into()
            } else {
                "Not installed.".into()
            }
        }
    }
}

/// What can be done with an engine.
fn controls(
    choice: Choice,
    now: Choice,
    is_here: bool,
    fetching: &Fetching,
    model: &Entity<WebModel>,
) -> AnyElement {
    let does = |title, act: fn(&mut WebModel, &mut gpui_kit::Context<WebModel>)| {
        let model = model.clone();
        button(title, move |_, cx| model.update(cx, act))
    };
    let own = match (choice, fetching) {
        (Choice::Downloaded, Fetching::Loading(_)) => {
            vec![does("Stop", WebModel::stop_download)]
        }
        (Choice::Downloaded, _) if is_here => vec![
            does("Update", WebModel::download),
            does("Remove", WebModel::remove_download),
        ],
        (Choice::Downloaded, _) => vec![does("Download", WebModel::download)],
        _ => Vec::new(),
    };
    let standing = if choice == now {
        let words = if is_here { "In use" } else { "Chosen" };
        Some(div().text_sm().child(words).into_any_element())
    } else {
        is_here.then(|| {
            let id = gpui_kit::SharedString::from(format!("use-{}", choice.name()));
            word_button(id, "Use", Room::Bar)
                .accessibility_label(format!("Use {}", choice.name()))
                .on_click(move |_, _, cx| {
                    change_settings::<Settings>(cx, |it| it.engine = choice);
                })
                .into_any_element()
        })
    };
    div()
        .flex()
        .items_center()
        .gap(space::SMALL)
        .children(own)
        .children(standing)
        .into_any_element()
}

fn clearing(view: &SettingsView) -> Setting {
    let (this, is_sure) = (view.this.clone(), view.clears_web);
    Setting::new("Data of websites", move || {
        let title = if is_sure {
            "Yes, delete all of it"
        } else {
            "Delete…"
        };
        word_button("clear-web", title, Room::Bar).on_click(move |_, _, cx| {
            // Fails only while the dialog closes.
            let _ = this.update(cx, SettingsView::clear_web);
        })
    })
    .about("Cookies, logins and the cache. Open pages begin anew.")
    .words("clear history cookies cache privacy")
}
