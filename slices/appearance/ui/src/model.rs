//! [`AppearanceModel`]: keeps the look on screen equal to what was chosen.
//!
//! The files of themes are read in the background. Each kind of work has one
//! slot for its task, and starting it again drops the older task, so a slow
//! answer can never replace a newer one.

use std::sync::{Arc, Mutex, PoisonError};

use gpui_kit::{App, AppContext as _, Context, Entity, Task, Window};
use onyx_appearance::{Catalogue, Resolved, Settings, Store, ThemeChoice, ThemeService, resolve};
use onyx_core::AbsPath;
use onyx_theme::Appearance;
use onyx_ui::appearance_of;

/// The theme choices of the user, in effect.
pub struct AppearanceModel {
    service: Arc<dyn ThemeService>,
    /// Missing when the system does not say where settings go. Choices then last
    /// until Onyx is closed.
    store: Option<Arc<Mutex<Store>>>,
    settings: Settings,
    /// What the desktop prefers now.
    system: Appearance,
    file_problem: Option<String>,
    problems: Vec<String>,
    catalogue: Option<Arc<Catalogue>>,
    applying: Task<()>,
    listing: Task<()>,
    saving: Task<()>,
}

/// Everything the model needs to start, read from disk.
pub struct Loaded {
    service: Arc<dyn ThemeService>,
    store: Option<Store>,
    settings: Settings,
    system: Appearance,
    file_problem: Option<String>,
    resolved: Resolved,
}

impl Loaded {
    /// Reads the settings in `folder` and the theme they name. Blocks.
    #[must_use]
    pub fn read(
        service: Arc<dyn ThemeService>,
        folder: Option<&AbsPath>,
        system: Appearance,
    ) -> Self {
        let (store, settings, problem) = match folder.map(Store::open_in) {
            Some((store, settings, problem)) => (Some(store), settings, problem),
            None => (None, Settings::default(), None),
        };
        Self {
            resolved: resolve(&settings, system, &*service),
            file_problem: problem.map(|problem| problem.to_string()),
            service,
            store,
            settings,
            system,
        }
    }
}

impl AppearanceModel {
    /// Loads the look and shows it. Open the first window when the task is done,
    /// and it has the right colours from its first frame.
    pub fn start(
        service: Arc<dyn ThemeService>,
        folder: Option<AbsPath>,
        cx: &App,
    ) -> Task<Entity<Self>> {
        let system = appearance_of(cx.window_appearance());
        cx.spawn(async move |cx| {
            let loading =
                cx.background_spawn(async move { Loaded::read(service, folder.as_ref(), system) });
            let loaded = loading.await;
            cx.update(|cx| cx.new(|cx| Self::new(loaded, cx)))
        })
    }

    /// Shows a look that is already loaded.
    pub fn new(loaded: Loaded, cx: &mut Context<Self>) -> Self {
        let mut model = Self {
            service: loaded.service,
            store: loaded.store.map(|store| Arc::new(Mutex::new(store))),
            settings: loaded.settings,
            system: loaded.system,
            file_problem: loaded.file_problem,
            problems: Vec::new(),
            catalogue: None,
            applying: Task::ready(()),
            listing: Task::ready(()),
            saving: Task::ready(()),
        };
        onyx_ui::set_density(model.settings.density, cx);
        onyx_ui::set_panes(model.settings.panes, cx);
        onyx_ui::set_fonts(model.settings.fonts.clone(), cx);
        model.show(loaded.resolved, cx);
        model
    }

    /// The choices in effect.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Everything on offer, once [`Self::list`] has found it.
    #[must_use]
    pub fn catalogue(&self) -> Option<&Arc<Catalogue>> {
        self.catalogue.as_ref()
    }

    /// Sentences the user should see, most important first.
    pub fn problems(&self) -> impl Iterator<Item = &str> {
        let file = self.file_problem.iter();
        file.chain(&self.problems).map(String::as_str)
    }

    /// What is wanted, light or dark. A theme that is only one of them looks as it does.
    #[must_use]
    pub fn appearance(&self) -> Appearance {
        self.settings.brightness.given(self.system)
    }

    /// Changes the look, now and at the next start.
    pub fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Settings)) {
        let before = self.settings.clone();
        change(&mut self.settings);
        if self.settings == before {
            return;
        }
        onyx_ui::set_density(self.settings.density, cx);
        onyx_ui::set_panes(self.settings.panes, cx);
        onyx_ui::set_fonts(self.settings.fonts.clone(), cx);
        // The mark on the chosen card moves at once, before the files are read.
        cx.notify();
        self.refresh(cx);
        self.save(cx);
    }

    /// Uses other colours.
    pub fn choose_theme(&mut self, theme: ThemeChoice, cx: &mut Context<Self>) {
        self.change(cx, |settings| settings.theme = theme);
    }

    /// Goes from light to dark, or back.
    pub fn switch_brightness(&mut self, cx: &mut Context<Self>) {
        let system = self.system;
        self.change(cx, |settings| settings.switch_brightness(system));
    }

    /// Follows the system while the window is open: light and dark at once, and
    /// other changes when the user comes back to the window. No desktop tells us
    /// about every change to its theme files, and looking at them all the time
    /// would waste power.
    pub fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.observe_window_appearance(window, |model, window, cx| {
            model.system_is(appearance_of(window.appearance()), cx);
        })
        .detach();
        cx.observe_window_activation(window, |model, window, cx| {
            if window.is_window_active() {
                model.refresh(cx);
            }
        })
        .detach();
        self.system_is(appearance_of(window.appearance()), cx);
    }

    /// Looks for everything on offer. The last result stays until then.
    pub fn list(&mut self, cx: &mut Context<Self>) {
        let service = Arc::clone(&self.service);
        let work = cx.background_spawn(async move { Catalogue::load(&*service) });
        self.listing = cx.spawn(async move |model, cx| {
            let catalogue = work.await;
            // Fails only when the app is closing.
            let _ = model.update(cx, |model, cx| {
                model.catalogue = Some(Arc::new(catalogue));
                cx.notify();
            });
        });
    }

    fn system_is(&mut self, system: Appearance, cx: &mut Context<Self>) {
        if self.system != system {
            self.system = system;
            self.refresh(cx);
        }
    }

    /// Reads the chosen theme again and shows it if it differs.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let (service, settings) = (Arc::clone(&self.service), self.settings.clone());
        let system = self.system;
        let work = cx.background_spawn(async move { resolve(&settings, system, &*service) });
        self.applying = cx.spawn(async move |model, cx| {
            let resolved = work.await;
            let _ = model.update(cx, |model, cx| model.show(resolved, cx));
        });
    }

    fn show(&mut self, resolved: Resolved, cx: &mut Context<Self>) {
        if self.problems != resolved.problems {
            for problem in &resolved.problems {
                log::warn!("{problem}");
            }
            self.problems = resolved.problems;
            cx.notify();
        }
        // Drawing everything again is wasted work when nothing changed.
        if !onyx_ui::shows(&resolved.look, cx) {
            onyx_ui::set_look(resolved.look, cx);
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.store.clone() else {
            return;
        };
        let settings = self.settings.clone();
        // Unlike the other tasks, an older save is waited for and not dropped:
        // two at once could end with the older choice in the file.
        let earlier = std::mem::replace(&mut self.saving, Task::ready(()));
        self.saving = cx.spawn(async move |model, cx| {
            earlier.await;
            let work = cx.background_spawn(async move {
                // A panic elsewhere cannot leave the store half changed.
                let mut store = store.lock().unwrap_or_else(PoisonError::into_inner);
                store.save(&settings)
            });
            let problem = work.await.err().map(|error| {
                log::warn!("could not save the appearance settings: {error}");
                format!("Your choice could not be saved: {error}.")
            });
            let _ = model.update(cx, |model, cx| {
                model.file_problem = problem;
                cx.notify();
            });
        });
    }
}

#[cfg(test)]
mod tests;
