//! What [`Sharing`] is told by the talk: where it is, and the slides.

use std::time::Duration;

use gpui_kit::Context;
use onyx_guests::talk::{Detail, Note, Scene, View};
use onyx_guests::{Drawn, Settings};
use onyx_ui::ActiveSettings as _;

use super::Sharing;

impl Sharing {
    /// The talk has left what the audience sees.
    pub fn leaves(&mut self) {
        self.is_seen = false;
        if let Some(shared) = &mut self.shared {
            shared.host.moving();
        }
    }

    /// The audience sees this now. A slide that there is not is passed over.
    pub fn seen(&mut self, slide: u32, scene: Scene, drawn: Drawn, cx: &mut Context<Self>) {
        let Some(view) = View::new(self.view.deck(), slide, self.view.count(), scene) else {
            return;
        };
        (self.view, self.is_seen) = (view, true);
        self.act(cx, |host, now| host.shown(view, drawn, now));
        self.show(slide);
    }

    /// The watch was stopped or set back, or goes on.
    pub fn time(&mut self, passed: Duration, is_running: bool, cx: &mut Context<Self>) {
        self.time = (passed, is_running, cx.background_executor().now());
        self.act(cx, |host, now| host.time(passed, is_running, now));
    }

    /// The settings have changed, and perhaps what guests know of them.
    pub(crate) fn take_settings(&mut self, cx: &mut Context<Self>) {
        let Settings { name, signals, .. } = cx.settings();
        self.act(cx, |host, now| host.set_name(name.into(), now));
        self.act(cx, |host, now| host.set_signals(signals.into(), now));
    }

    /// All slides are made anew from here on, since the file has changed.
    pub fn renew(&mut self, count: u32) {
        let slide = self.view.slide().min(count.saturating_sub(1));
        if let Some(view) = View::new(self.view.deck() + 1, slide, count, self.view.scene()) {
            self.view = view;
        }
    }

    /// Which state of the file the slides have to be of.
    #[must_use]
    pub const fn deck(&self) -> u32 {
        self.view.deck()
    }

    /// Forgets the slides that guests should get.
    pub fn begin_slides(&self) {
        if let Some(shared) = &self.shared {
            let count = usize::try_from(self.view.count()).unwrap_or(usize::MAX);
            shared.wire.begin(self.view.deck(), count);
            self.show(self.view.slide());
        }
    }

    /// Tells the size of a slide, and what the speaker wrote for it.
    pub fn describe(&self, slide: u32, size: (f32, f32), note: Option<Note>) {
        if let Some(shared) = &self.shared {
            shared.wire.describe(slide, size, note);
        }
    }

    /// Takes the picture of a slide from this state of the file.
    pub fn picture(&self, deck: u32, slide: u32, detail: Detail, picture: Vec<u8>) {
        if let Some(shared) = &self.shared {
            shared.wire.picture(deck, slide, detail, picture);
        }
    }

    fn show(&self, slide: u32) {
        if let (Some(shared), Ok(slide)) = (&self.shared, usize::try_from(slide)) {
            shared.wire.show(slide);
        }
    }
}
