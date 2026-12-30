//! Brings a new version of Onyx in place, which closes the window like any other wish to
//! close it: nothing that is not saved is lost, and no job is cut off.

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Global, Subscription, Window};
use onyx_updates::Restart;
use onyx_updates_ui::{UpdateCard, UpdateEvent, UpdateModel};

use super::Shell;
use super::closing::Leaving;

/// What the window needs for updates.
pub(super) struct Updates {
    pub(super) model: Entity<UpdateModel>,
    pub(super) card: Entity<UpdateCard>,
    _events: Subscription,
}

impl Updates {
    pub(super) fn new(
        model: Entity<UpdateModel>,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        Self {
            _events: cx.subscribe_in(&model, window, Shell::on_update_event),
            card: cx.new(|cx| UpdateCard::new(model.clone(), cx)),
            model,
        }
    }
}

/// What happens after Onyx has written everything and ends.
pub(super) struct AfterEnd(pub(super) Restart);

impl Global for AfterEnd {}

/// Takes what was planned for the time after the end, if there is something.
pub(crate) fn after_end(cx: &App) -> Option<Restart> {
    Some(cx.try_global::<AfterEnd>()?.0.clone())
}

impl Shell {
    fn on_update_event(
        &mut self,
        _: &Entity<UpdateModel>,
        event: &UpdateEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.transfers.read(cx).is_busy() {
            self.updates.model.update(cx, |model, cx| {
                model.hinder(
                    "Files are still being copied or moved. Try again once that is done.",
                    cx,
                );
            });
            return;
        }
        // Installing takes a moment, so something may have been typed since the first time.
        let leaving = match event {
            UpdateEvent::InstallWanted => Leaving::Update,
            UpdateEvent::Installed(restart) => Leaving::Restart(restart.clone()),
        };
        if !self.ask_before(leaving.clone(), window, cx) {
            self.leave(&leaving, window, cx);
        }
    }
}
