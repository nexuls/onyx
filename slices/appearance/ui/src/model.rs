//! [`AppearanceModel`]: keeps the look on screen equal to what was chosen.
//!
//! The files of themes are read in the background. Each kind of work has one
//! slot for its task, and starting it again drops the older task, so a slow
//! answer can never replace a newer one.

use std::sync::{Arc, Mutex, PoisonError};

use gpui_kit::{App, AppContext as _, Context, Entity, Task, Window};
use onyx_appearance::{
    Catalogue, IconChoice, Resolved, Settings, Store, ThemeChoice, ThemeService, resolve,
};
use onyx_core::AbsPath;
use onyx_theme::{Appearance, Density};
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

    /// Uses other colours, now and at the next start.
    pub fn choose_theme(&mut self, theme: ThemeChoice, cx: &mut Context<Self>) {
        self.settings.theme = theme;
        self.changed(cx);
    }

    /// Uses other icons, now and at the next start.
    pub fn choose_icons(&mut self, icons: IconChoice, cx: &mut Context<Self>) {
        self.settings.icons = icons;
        self.changed(cx);
    }

    /// Packs rows tighter or looser, now and at the next start.
    pub fn choose_density(&mut self, density: Density, cx: &mut Context<Self>) {
        self.settings.density = density;
        onyx_ui::set_density(density, cx);
        cx.notify();
        self.save(cx);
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
        let (service, system) = (Arc::clone(&self.service), self.system);
        let work = cx.background_spawn(async move { Catalogue::load(system, &*service) });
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
            // Its previews show what each theme gives in light or dark.
            if self.catalogue.is_some() {
                self.list(cx);
            }
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        // The mark on the chosen card moves at once, before the files are read.
        cx.notify();
        self.refresh(cx);
        self.save(cx);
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
