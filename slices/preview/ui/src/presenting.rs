//! [`Presentation`]: a document as a talk in full screen (PRV-14).
//!
//! It is held by the document that it was started from, and by its windows. One shows the
//! slides to the audience. A second one, for the speaker, has the next slide and the time.
//! Both only draw what is here, so that they always agree.

use std::rc::Rc;

use gpui_kit::prelude::*;
use gpui_kit::{
    ActivityGuard, AnyWindowHandle, App, Context, DisplayId, Entity, EventEmitter, SharedString,
    Subscription, Task, Window,
};
use onyx_preview::{
    Awake, Desk, Document, Ink, Leaving, Move, Scene, Shade, Show, Stopwatch, Tool, keep_awake,
};

use self::hand::Hand;
use self::windows::{Part, close};

pub(crate) mod commands;
mod drawing;
mod floating;
mod grid_view;
mod hand;
mod laser;
mod links;
mod notes;
mod options;
mod pointer;
mod pointing;
mod pulling;
mod slide_view;
mod speaker;
mod strip;
#[cfg(test)]
mod tests;
mod thumb;
mod toolbox;
mod window;
mod windows;
mod writing;

/// A talk that goes on.
pub(crate) struct Presentation {
    name: SharedString,
    document: Rc<Document>,
    show: Show,
    watch: Stopwatch,
    hand: Hand,
    desk: Desk,
    ink: Ink,
    /// How many slides of the grid are beside each other.
    columns: usize,
    /// Where it was started. Without that window there is no app any more.
    opener: AnyWindowHandle,
    /// The screen that the speaker looks at.
    home: Option<DisplayId>,
    windows: Vec<(AnyWindowHandle, Part)>,
    /// Whether the windows have changed their parts.
    is_swapped: bool,
    is_over: bool,
    /// Dropped with this, which lets the screen go dark again.
    _awake: Task<(Option<Awake>, Option<ActivityGuard>)>,
    _closed: Subscription,
}

/// The talk is over.
pub(crate) struct Ended;

impl EventEmitter<Ended> for Presentation {}

impl Presentation {
    /// Begins a talk with a slide. The slides go to another screen, if there is one, and
    /// the speaker gets the view with the next slide here.
    pub(crate) fn start(
        name: SharedString,
        document: Rc<Document>,
        ink: Ink,
        slide: usize,
        window: &Window,
        cx: &mut App,
    ) -> Entity<Self> {
        let home = window.display(cx).map(|it| it.id());
        let mut displays = cx.displays().into_iter().map(|it| it.id());
        let elsewhere = displays.find(|it| home.is_some_and(|home| home != *it));
        let opener = window.window_handle();
        let this = cx.new(|cx| Self {
            name,
            show: Show::new(slide, document.contents().pages.len()),
            document,
            watch: Stopwatch::start(cx.background_executor().now()),
            hand: Hand::default(),
            desk: hand::last_desk(cx),
            ink,
            columns: 1,
            opener,
            home,
            windows: Vec::new(),
            is_swapped: false,
            is_over: false,
            _awake: stay_awake(cx),
            _closed: Self::follow_windows(cx),
        });
        this.update(cx, |this, cx| {
            this.open(Part::Audience, elsewhere.or(home), cx);
            if elsewhere.is_some() {
                this.open(Part::Speaker, home, cx);
            }
        });
        this
    }

    /// The slide that is on.
    pub(crate) const fn slide(&self) -> usize {
        self.show.slide()
    }

    /// What was drawn, so that the next talk about the document has it as well.
    pub(crate) fn ink(&self) -> Ink {
        self.ink.clone()
    }

    /// The file has changed. The talk goes on with the new state.
    pub(crate) fn renew(&mut self, document: Rc<Document>, cx: &mut Context<Self>) {
        self.show.resize(document.contents().pages.len());
        self.document = document;
        cx.notify();
    }

    fn go(&mut self, way: Move, cx: &mut Context<Self>) {
        self.change(|show| show.go(way), cx);
    }

    fn go_to(&mut self, slide: usize, cx: &mut Context<Self>) {
        self.change(|show| show.go_to(slide), cx);
    }

    fn toggle_empty(&mut self, shade: Shade, cx: &mut Context<Self>) {
        self.change(|show| show.toggle_empty(shade), cx);
    }

    fn change(&mut self, change: impl FnOnce(&mut Show), cx: &mut Context<Self>) {
        let before = self.show.slide();
        change(&mut self.show);
        if before != self.show.slide() {
            // The dot comes back when the pointer moves, and does not mark what nobody meant.
            self.hold(self.hand.tool, cx);
        }
        cx.notify();
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        if self.show.scene() == Scene::Slide && self.hand.tool != Tool::Pointer {
            // The first press only puts the tool away.
            self.hold(Tool::Pointer, cx);
        } else if self.show.leave() == Leaving::Ends {
            self.end(cx);
        }
        cx.notify();
    }

    pub(crate) fn end(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.is_over, true) {
            return;
        }
        for (window, _) in std::mem::take(&mut self.windows) {
            close(window, cx);
        }
        cx.emit(Ended);
    }
}

/// Keeps the screen on, and the computer from sleeping.
fn stay_awake(cx: &App) -> Task<(Option<Awake>, Option<ActivityGuard>)> {
    let reason = "A presentation is shown";
    let sleep = cx.prevent_idle_sleep(reason);
    // Tests have no business with the desktop they run on.
    let screen = (!cfg!(test)).then(|| cx.background_spawn(async move { keep_awake(reason) }));
    cx.spawn(async move |_| {
        let screen = match screen {
            Some(screen) => screen.await.map(Some),
            None => Ok(None),
        };
        let sleep = sleep.await;
        if let Err(error) = &screen {
            log::warn!("the screen may go dark during the talk: {error}");
        }
        if let Err(error) = &sleep {
            log::info!("the computer may sleep during the talk: {error:#}");
        }
        (screen.unwrap_or_default(), sleep.ok())
    })
}
