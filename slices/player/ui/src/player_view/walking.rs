//! The other files of the folder, and what happens at the end (PLY-07).
//!
//! Only a film in a tab goes on to them. In the sidebar and on the card of the quick preview
//! the file is the one that is chosen in the folder, so the film cannot change it.

use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Task};
use onyx_core::AbsPath;
use onyx_player::AtEnd;
use onyx_player::{Beside, Speed, Way};

use super::cover::Cover;
use super::sign::Sign;
use super::words::Words;
use super::{PlayerEvent, PlayerView, Start};
use crate::habits;

#[derive(Default)]
pub(super) enum Walk {
    /// It stays with its file.
    #[default]
    Never,
    Folder {
        /// As it was when somebody looked last.
        beside: Beside,
        looking: Task<()>,
    },
}

impl PlayerView {
    /// From now on it can go on to the other files of its folder.
    pub fn walk_through_folder(&mut self, cx: &mut Context<Self>) {
        self.walk = Walk::Folder {
            beside: Beside::default(),
            looking: Task::ready(()),
        };
        self.look_around(cx);
    }

    /// Whether it goes on to other files at all.
    pub(super) const fn walks(&self) -> bool {
        matches!(self.walk, Walk::Folder { .. })
    }

    /// The file on this side of its own, if it goes there.
    pub(super) const fn beside(&self, way: Way) -> Option<&AbsPath> {
        match &self.walk {
            Walk::Never => None,
            Walk::Folder { beside, .. } => beside.get(way),
        }
    }

    /// Looks which files are beside this one.
    pub(super) fn look_around(&mut self, cx: &mut Context<Self>) {
        self.look_beside(cx, |_, _| {});
    }

    /// Goes to the file on this side, or asks the app for it.
    pub(super) fn step(&mut self, way: Way, cx: &mut Context<Self>) {
        match self.walk {
            Walk::Never => cx.emit(PlayerEvent::StepWanted(way)),
            Walk::Folder { .. } => self.go_beside(way, cx),
        }
    }

    /// Goes to the file on this side. Others may have come since somebody looked.
    pub(super) fn go_beside(&mut self, way: Way, cx: &mut Context<Self>) {
        self.look_beside(cx, move |view, cx| {
            if let Some(path) = view.beside(way).cloned() {
                view.change_to(path, cx);
            }
        });
    }

    fn look_beside(
        &mut self,
        cx: &mut Context<Self>,
        go_on: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let Walk::Folder { looking, .. } = &mut self.walk else {
            return;
        };
        let path = self.path.clone();
        let found = cx.background_spawn(async move { Beside::read(&path) });
        *looking = cx.spawn(async move |view, cx| {
            let found = found.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                if let Walk::Folder { beside, .. } = &mut view.walk {
                    *beside = found;
                }
                view.announce(cx);
                cx.notify();
                go_on(view, cx);
            });
        });
    }

    /// Plays another file in the same place.
    fn change_to(&mut self, path: AbsPath, cx: &mut Context<Self>) {
        self.note_after(Duration::ZERO, cx);
        self.forget_pictures(cx);
        self.content = Self::read(&path, cx);
        self.path = path;
        (self.start, self.noted) = (Start::AtOnce, Duration::ZERO);
        self.poster = super::Poster::default();
        self.cover = Cover::default();
        self.words = Words::default();
        (self.sign, self.pressed, self.resizing) = (None, None, None);
        self.look_around(cx);
        cx.emit(PlayerEvent::FileChanged);
        cx.notify();
    }

    /// The film is over, and the user may want more.
    pub(super) fn ended(&mut self, cx: &mut Context<Self>) {
        match habits::now(cx).at_end {
            AtEnd::Stop => {}
            AtEnd::Repeat => self.play(cx),
            AtEnd::Next => self.go_beside(Way::On, cx),
        }
    }

    /// Chooses what happens at the end, or takes that back.
    pub(super) fn turn_end(&mut self, wanted: AtEnd, cx: &mut Context<Self>) {
        let is_on = habits::now(cx).at_end == wanted;
        let next = if is_on { AtEnd::Stop } else { wanted };
        self.set_end(next, cx);
        self.show_sign(Sign::AtEnd(next), cx);
    }

    pub(super) fn set_end(&mut self, at_end: AtEnd, cx: &mut Context<Self>) {
        habits::change(cx, |habits| habits.at_end = at_end);
        self.announce(cx);
        cx.notify();
    }

    /// Remembers the speed for the files that follow.
    pub(super) fn set_speed(&mut self, speed: Speed, cx: &mut Context<Self>) {
        self.speed = speed;
        self.act(cx, |player| player.set_speed(speed));
    }
}
