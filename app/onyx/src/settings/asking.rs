//! What the settings ask the desktop for: folders, and files to export to or import from.

use std::path::Path;
use std::rc::Rc;

use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, PathPromptOptions, SharedString, WeakEntity, Window, div};
use onyx_appearance::Settings as Looks;
use onyx_apps::Elsewhere;
use onyx_browse::ViewSettings;
use onyx_core::AbsPath;
use onyx_settings::{Bundle, General};
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;
use onyx_web::ConfirmedClearing;

use super::choices::{Choices, Choose, Field, Shared, Source as _};
use super::setting::Setting;
use super::{Said, SettingsView};
use crate::memory::shared::KINDS;

/// A button at the end of a line.
pub(super) fn button(
    title: &'static str,
    press: impl Fn(&mut Window, &mut App) + 'static,
) -> Button {
    word_button(title, title, Room::Bar).on_click(move |_, window, cx| press(window, cx))
}

/// A line with a folder, which is home until another one is chosen.
pub(super) fn folder(
    all: &Choices<General, Shared>,
    title: &'static str,
    field: Field<General, Option<AbsPath>>,
    view: &SettingsView,
) -> Setting {
    let view = view.this.clone();
    all.custom(title, field, move |now, choose| {
        let shown = now.map_or("Home".into(), |folder| {
            SharedString::from(folder.as_path().display().to_string())
        });
        let choose: Choose<AbsPath> =
            Rc::new(move |folder, window, cx| choose(Some(folder), window, cx));
        div()
            .flex()
            .items_center()
            .gap(space::SMALL)
            .child(div().text_sm().child(shown))
            .child(button("Choose…", move |window, cx| {
                ask_for_folder(&view, Rc::clone(&choose), window, cx);
            }))
    })
}

fn ask_for_folder(
    view: &WeakEntity<SettingsView>,
    choose: Choose<AbsPath>,
    window: &mut Window,
    cx: &mut App,
) {
    let asked = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    let view = view.clone();
    let answered = window.spawn(cx, async move |cx| {
        let answer = asked.await;
        let _ = cx.update(|window, cx| match answer {
            Ok(Ok(Some(paths))) => {
                let folder = paths.into_iter().next();
                if let Some(folder) = folder.and_then(|folder| AbsPath::parse(folder).ok()) {
                    choose(folder, window, cx);
                }
            }
            // The user has thought better of it.
            Ok(Ok(None)) | Err(_) => {}
            Ok(Err(error)) => {
                let _ = view.update(cx, |view, cx| view.say_no_dialog(&error, cx));
            }
        });
    });
    answered.detach();
}

impl SettingsView {
    fn say(&mut self, said: Said, cx: &mut Context<Self>) {
        self.said = Some(said);
        cx.notify();
    }

    fn say_no_dialog(&mut self, error: &impl std::fmt::Display, cx: &mut Context<Self>) {
        let text = format!("The desktop could not ask for a file: {error}");
        self.say(Said::Problem(text.into()), cx);
    }

    /// Lets the office documents be converted again.
    pub(super) fn clear_documents(&mut self, cx: &mut Context<Self>) {
        let cleared = cx.background_spawn(async { onyx_preview::forget_documents() });
        self.waiting = cx.spawn(async move |view, cx| {
            let said = match cleared.await {
                Ok(()) => Said::Done("The converted documents are gone.".into()),
                Err(error) => Said::Problem(format!("They could not be cleared: {error}").into()),
            };
            let _ = view.update(cx, |view, cx| view.say(said, cx));
        });
    }

    /// Everything that the user has set up.
    pub(super) fn packed(&self, cx: &App) -> Bundle {
        let mut bundle = Bundle::default();
        for kind in &KINDS {
            (kind.pack)(&mut bundle, cx);
        }
        bundle.insert(self.appearance.read(cx).settings());
        bundle.insert(&self.files.read(cx).settings(cx));
        bundle.insert(&self.apps.elsewhere());
        bundle
    }

    /// Uses the settings from another computer. What is not among them stays.
    pub(super) fn unpack(&mut self, bundle: &Bundle, cx: &mut Context<Self>) {
        for kind in &KINDS {
            (kind.unpack)(bundle, cx);
        }
        if let Some(looks) = bundle.get::<Looks>() {
            self.appearance
                .change(cx, |now: &mut Looks| now.clone_from(&looks));
        }
        if let Some(view) = bundle.get::<ViewSettings>() {
            self.files.change(cx, |now: &mut ViewSettings| *now = view);
        }
        if let Some(elsewhere) = bundle.get::<Elsewhere>() {
            self.open_elsewhere(elsewhere, cx);
        }
    }

    fn open_elsewhere(&self, elsewhere: Elsewhere, cx: &mut Context<Self>) {
        self.apps.choose(elsewhere.clone());
        self.memory
            .update(cx, |memory, cx| memory.remember_apps(elsewhere, cx));
    }

    /// The first press only asks whether the user is sure.
    pub(super) fn reset_everything(&mut self, cx: &mut Context<Self>) {
        self.is_sure = !self.is_sure;
        if !self.is_sure {
            for kind in &KINDS {
                (kind.reset)(cx);
            }
            self.appearance
                .change(cx, |looks: &mut Looks| *looks = Looks::default());
            self.files.change(cx, |view: &mut ViewSettings| {
                *view = ViewSettings::default();
            });
            self.open_elsewhere(Elsewhere::default(), cx);
            self.said = Some(Said::Done("Everything is as at the first start.".into()));
        }
        cx.notify();
    }

    /// The same for what websites have stored.
    pub(super) fn clear_web(&mut self, cx: &mut Context<Self>) {
        self.clears_web = !self.clears_web;
        if !self.clears_web {
            let confirmed = ConfirmedClearing::by_user();
            self.web.update(cx, |web, cx| web.clear(confirmed, cx));
        }
        cx.notify();
    }

    pub(super) fn export(&mut self, cx: &mut Context<Self>) {
        let text = self.packed(cx).to_text();
        let home = onyx_platform::home_folder();
        let home = home.as_ref().map_or(Path::new("/"), AbsPath::as_path);
        let asked = cx.prompt_for_new_path(home, Some("onyx-settings.json"));
        self.waiting = cx.spawn(async move |view, cx| {
            let said = match asked.await {
                Ok(Ok(Some(path))) => {
                    let written = cx.background_spawn(async move { write_new(&path, &text) });
                    match written.await {
                        Ok(()) => Said::Done("The settings were exported.".into()),
                        Err(error) => {
                            Said::Problem(format!("The file could not be written: {error}").into())
                        }
                    }
                }
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => {
                    let _ = view.update(cx, |view, cx| view.say_no_dialog(&error, cx));
                    return;
                }
            };
            let _ = view.update(cx, |view, cx| view.say(said, cx));
        });
    }

    pub(super) fn import(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        self.waiting = cx.spawn(async move |view, cx| {
            let path = match asked.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => {
                    let _ = view.update(cx, |view, cx| view.say_no_dialog(&error, cx));
                    return;
                }
            };
            let Some(path) = path else {
                return;
            };
            let read = cx.background_spawn(async move { std::fs::read_to_string(path) });
            let read = read.await.map_err(|error| error.to_string());
            let bundle =
                read.and_then(|text| Bundle::parse(&text).map_err(|error| error.to_string()));
            let _ = view.update(cx, |view, cx| match bundle {
                Ok(bundle) => {
                    view.unpack(&bundle, cx);
                    view.say(Said::Done("The settings were imported.".into()), cx);
                }
                Err(error) => {
                    let text = format!("Nothing was imported: {error}");
                    view.say(Said::Problem(text.into()), cx);
                }
            });
        });
    }
}

/// Never replaces anything, whatever the desktop has asked.
fn write_new(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut file = std::fs::File::create_new(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn exporting_never_replaces_a_file() {
        let tree = Tree::new(&["old.json = mine"]);
        assert!(write_new(&tree.at("old.json"), "new").is_err());
        assert_eq!(
            std::fs::read_to_string(tree.at("old.json")).unwrap(),
            "mine"
        );
        write_new(&tree.at("new.json"), "new").unwrap();
        assert_eq!(std::fs::read_to_string(tree.at("new.json")).unwrap(), "new");
    }
}
