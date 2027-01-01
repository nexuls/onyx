//! [`WebModel`]: the engine that all browser tabs share.
//!
//! It starts with the first page and ends some time after the last, so that whoever does not
//! browse pays nothing for it. If the user chooses another one, the tabs move over.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Global, SharedString, Subscription, Task, WeakEntity};
use onyx_ui::{ActiveSettings as _, follow_settings};
use onyx_web::{
    Available, Choice, Engine, Hearing, Locations, News, Order, Settings, StartError, TabId,
};

use crate::WebView;

mod getting;
mod rate;

pub use getting::Fetching;

/// How long the engine waits for another tab.
const REST: Duration = Duration::from_secs(60);

/// A tab that nobody takes in could tell things for ever.
const MOST_EARLY: usize = 200;

type Find = Arc<dyn Fn() -> Option<Locations> + Send + Sync>;

pub(crate) enum Running {
    No,
    Starting,
    On(Engine),
    /// The engine that was chosen is not on this computer.
    Missing,
    Failed(SharedString),
}

/// See the module.
pub struct WebModel {
    /// Asking the system for its folders blocks.
    pub(crate) find: Find,
    pub(crate) running: Running,
    /// What `running` is about.
    choice: Choice,
    /// Starts the engine and then listens to it.
    hearing: Task<()>,
    resting: Task<()>,
    views: HashMap<TabId, WeakEntity<WebView>>,
    /// What was told about tabs that no view shows yet.
    early: Vec<(TabId, News)>,
    last: u64,
    /// How many pictures the screen shows in a second.
    pub(crate) rate: f64,
    is_measured: bool,
    pub(crate) here: Option<Available>,
    pub(crate) fetching: Fetching,
    pub(crate) fetch: Task<()>,
    _settings: Subscription,
}

struct Shared(Entity<WebModel>);

impl Global for Shared {}

impl WebModel {
    /// The one that all share, with its things in the folders of the user.
    pub fn shared(cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<Shared>() {
            return shared.0.clone();
        }
        Self::share(Locations::of_user, cx)
    }

    /// Makes one that keeps its things elsewhere, as tests do. Call it before all else.
    pub fn share(
        find: impl Fn() -> Option<Locations> + Send + Sync + 'static,
        cx: &mut App,
    ) -> Entity<Self> {
        let model = cx.new(|cx| Self {
            find: Arc::new(find),
            running: Running::No,
            choice: cx.settings::<Settings>().engine,
            hearing: Task::ready(()),
            resting: Task::ready(()),
            views: HashMap::new(),
            early: Vec::new(),
            last: 0,
            rate: 60.0,
            is_measured: false,
            here: None,
            fetching: Fetching::Nothing,
            fetch: Task::ready(()),
            _settings: follow_settings::<Settings, _>(cx, Self::follow),
        });
        cx.set_global(Shared(model.clone()));
        model
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let choice = cx.settings::<Settings>().engine;
        if choice != self.choice {
            self.choice = choice;
            self.restart(cx);
        }
    }

    /// Ends the engine. Tabs begin anew if there are any.
    pub(crate) fn restart(&mut self, cx: &mut Context<Self>) {
        self.end(Running::No, cx);
        if !self.views.is_empty() {
            self.wake(cx);
        }
    }

    fn end(&mut self, running: Running, cx: &mut Context<Self>) {
        self.running = running;
        self.hearing = Task::ready(());
        self.early.clear();
        cx.notify();
        for view in self.views.values() {
            // Fails only for one that is about to go.
            let _ = view.update(cx, WebView::forget_engine);
        }
    }

    /// Starts the engine, unless it runs.
    pub(crate) fn wake(&mut self, cx: &mut Context<Self>) {
        self.resting = Task::ready(());
        let is_off = matches!(self.running, Running::No);
        if !is_off || self.choice == Choice::UsersBrowser {
            return;
        }
        self.running = Running::Starting;
        let (choice, find) = (self.choice, Arc::clone(&self.find));
        let start = cx.background_spawn(async move {
            let locations = find().ok_or(StartError::Missing)?;
            choice.start(&locations)
        });
        self.hearing = cx.spawn(async move |model, cx| {
            let hearing = match start.await {
                Ok((engine, hearing)) => {
                    let on = model.update(cx, |model, cx| {
                        model.running = Running::On(engine);
                        cx.notify();
                    });
                    if on.is_err() {
                        return;
                    }
                    hearing
                }
                Err(error) => {
                    let _ = model.update(cx, |model, cx| model.take_failure(&error, cx));
                    return;
                }
            };
            Self::listen(&model, hearing, cx).await;
            // Fails only while Onyx ends.
            let _ = model.update(cx, |model, cx| {
                let words = "The browser engine has ended.".into();
                model.end(Running::Failed(words), cx);
            });
        });
        cx.notify();
    }

    fn take_failure(&mut self, error: &StartError, cx: &mut Context<Self>) {
        log::info!("no browser engine: {error}");
        match error {
            StartError::Missing => {
                self.look(cx);
                self.running = Running::Missing;
            }
            StartError::Failed(_) => {
                self.running = Running::Failed("The browser engine did not start.".into());
            }
        }
        cx.notify();
    }

    async fn listen(model: &WeakEntity<Self>, hearing: Hearing, cx: &mut gpui_kit::AsyncApp) {
        while let Ok(first) = hearing.recv().await {
            let mut all = vec![first];
            while let Ok(more) = hearing.try_recv() {
                all.push(more);
            }
            let Ok(told) = model.update(cx, |model, _| model.sort_out(all)) else {
                return;
            };
            // Not inside of the update, since tabs answer at once.
            for (view, news) in told {
                // Fails only for one that is about to go.
                let _ = view.update(cx, |view, cx| view.hear(news, cx));
            }
        }
    }

    /// Finds out who has to hear what.
    fn sort_out(&mut self, all: Vec<(TabId, News)>) -> Vec<(WeakEntity<WebView>, News)> {
        // If several pictures of a tab wait, only the last is worth drawing.
        let mut last = HashMap::new();
        for (at, (tab, news)) in all.iter().enumerate() {
            if matches!(news, News::Drawn(_)) {
                last.insert(*tab, at);
            }
        }
        let mut told = Vec::new();
        for (at, (tab, news)) in all.into_iter().enumerate() {
            if matches!(news, News::Drawn(_)) && last.get(&tab) != Some(&at) {
                continue;
            }
            match self.views.get(&tab) {
                Some(view) => told.push((view.clone(), news)),
                None if self.early.len() < MOST_EARLY => self.early.push((tab, news)),
                None => {}
            }
        }
        told
    }

    /// Takes in a tab, and gives it a number if it has none.
    pub(crate) fn join(&mut self, tab: Option<TabId>, view: WeakEntity<WebView>) -> TabId {
        let tab = tab.unwrap_or_else(|| {
            self.last += 1;
            TabId(self.last)
        });
        self.views.insert(tab, view);
        tab
    }

    /// What was told about a tab before it had a view.
    pub(crate) fn take_early(&mut self, tab: TabId) -> Vec<News> {
        let early = std::mem::take(&mut self.early).into_iter();
        let (ours, others): (Vec<_>, Vec<_>) = early.partition(|(of, _)| *of == tab);
        self.early = others;
        ours.into_iter().map(|(_, news)| news).collect()
    }

    /// Ends a tab.
    pub(crate) fn leave(&mut self, tab: TabId, cx: &mut Context<Self>) {
        self.send(tab, Order::Close);
        self.views.remove(&tab);
        if self.views.is_empty() {
            self.resting = cx.spawn(async move |model, cx| {
                cx.background_executor().timer(REST).await;
                // Fails only while Onyx ends.
                let _ = model.update(cx, |model, cx| {
                    if model.views.is_empty() {
                        model.end(Running::No, cx);
                    }
                });
            });
        }
    }

    pub(crate) fn send(&self, tab: TabId, order: Order) {
        if let Running::On(engine) = &self.running {
            engine.send(tab, order);
        }
    }

    /// Tries once more after something was wrong.
    pub(crate) fn try_again(&mut self, cx: &mut Context<Self>) {
        self.running = Running::No;
        self.wake(cx);
    }
}
