//! [`PlayerView`]: one film or song with its controls (PLY-01, PLY-02).
//!
//! It also goes on while nobody looks, for example behind another tab.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, Pixels, RenderImage, SharedString,
    Task, Window, size,
};
use onyx_core::AbsPath;
use onyx_player::awake::Awake;
use onyx_player::{Film, Player, State};

pub use self::left::SeenFilms;
pub use self::types::{Extent, PlayerEvent, PlayerTool, Start};

use self::controls::Controls;
use self::cover::Cover;
use self::sign::Shown;
use self::small::Small;
use self::words::Words;

mod bar;
mod commands;
mod controls;
mod cover;
mod driving;
mod left;
mod loading;
mod menu;
mod pressing;
mod render;
mod sign;
mod small;
#[cfg(test)]
mod tests;
mod title;
mod types;
mod volume;
mod words;

/// Plays one file.
pub struct PlayerView {
    path: AbsPath,
    content: Content,
    start: Start,
    /// The place that was noted last, for the next time.
    noted: Duration,
    extent: Extent,
    /// Where the film is drawn, and how many pixels of the screen one of ours has.
    room: Bounds<Pixels>,
    density: f32,
    focus: FocusHandle,
    tools: Vec<PlayerTool>,
    controls: Controls,
    /// What the last key did, for a moment.
    sign: Option<Shown>,
    /// Space or the mouse is held.
    pressed: Option<pressing::Pressed>,
    /// Sleeps until the next picture.
    driver: Option<Task<()>>,
    /// When the film was last drawn, and when a refresh of the screen has let it go on.
    drawn: Option<Instant>,
    refreshed: Option<Instant>,
    waits_for_screen: bool,
    /// What a song shows, and what lies over a film.
    cover: Cover,
    small: Small,
    words: Words,
    /// Waits until the size rests.
    resizing: Option<Task<()>>,
    /// Keeps the screen on while a film plays.
    awake: Option<Task<Option<Awake>>>,
}

enum Content {
    /// Somebody looks what is in the file.
    Reading {
        _reading: Task<()>,
    },
    /// That is known, but not yet how large it will be shown.
    Known(Arc<Film>),
    Playing(Box<Player<Arc<RenderImage>>>),
    /// There is nothing to play, and this is why.
    Failed(SharedString),
}

impl EventEmitter<PlayerEvent> for PlayerView {}

impl Focusable for PlayerView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PlayerView {
    /// Shows a file.
    pub fn new(path: AbsPath, start: Start, cx: &mut Context<Self>) -> Self {
        // The pictures lie on the graphics card too.
        cx.on_release(|view, cx| {
            if let Some(player) = view.player() {
                log::debug!("the film is over: {:?}", player.stats());
            }
            view.note_after(Duration::ZERO, cx);
            view.forget_pictures(cx);
        })
        .detach();
        Self {
            content: Self::read(&path, cx),
            path,
            start,
            noted: Duration::ZERO,
            extent: Extent::Inside,
            room: Bounds::default(),
            density: 1.0,
            focus: cx.focus_handle(),
            tools: Vec::new(),
            controls: Controls::default(),
            sign: None,
            pressed: None,
            driver: None,
            drawn: None,
            refreshed: None,
            waits_for_screen: false,
            cover: Cover::default(),
            small: Small::default(),
            words: Words::default(),
            resizing: None,
            awake: None,
        }
    }

    /// Adds buttons at the top right.
    pub fn set_tools(&mut self, tools: Vec<PlayerTool>) {
        self.tools = tools;
    }

    /// The file.
    #[must_use]
    pub const fn path(&self) -> &AbsPath {
        &self.path
    }

    /// The file has another path now, because it was moved or renamed.
    pub fn follow_to(&mut self, path: AbsPath, cx: &mut Context<Self>) {
        if let Some(player) = self.player_mut() {
            player.set_path(path.clone());
        }
        self.path = path;
        cx.notify();
    }

    /// How much room it wants. The app gives it.
    #[must_use]
    pub const fn extent(&self) -> Extent {
        self.extent
    }

    /// The app gives it another room, or takes it away.
    pub fn set_extent(&mut self, extent: Extent, cx: &mut Context<Self>) {
        if self.extent != extent {
            self.extent = extent;
            cx.notify();
        }
    }

    /// Asks the app for more room, or less.
    pub fn want(&mut self, extent: Extent, cx: &mut Context<Self>) {
        cx.emit(PlayerEvent::ExtentWanted(extent));
    }

    /// How many times as wide as high the film is, once that is known. Songs have no shape.
    #[must_use]
    pub fn shape(&self) -> Option<f32> {
        let film = match &self.content {
            Content::Known(film) => film,
            Content::Playing(player) => player.film(),
            Content::Reading { .. } | Content::Failed(_) => return None,
        };
        let size = film.vision.as_ref()?.size;
        #[expect(clippy::cast_precision_loss, reason = "no film has millions of pixels")]
        let shape = size.width() as f32 / size.height() as f32;
        Some(shape)
    }

    /// Whether it has something on screen, or knows that there is nothing.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        match &self.content {
            Content::Reading { .. } | Content::Known(_) => false,
            Content::Playing(player) => {
                player.picture().is_some() || player.film().vision.is_none()
            }
            Content::Failed(_) => true,
        }
    }

    /// Gives the keys to it.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// Plays as soon as it can.
    pub fn start(&mut self, cx: &mut Context<Self>) {
        self.start = Start::AtOnce;
        if self.player().is_some() {
            self.play(cx);
        }
    }

    /// Whether it goes on.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.player()
            .is_some_and(|player| matches!(player.state(), State::Playing | State::Waiting))
    }

    /// Whether there is nothing to see. Until the file is read, its name tells.
    #[must_use]
    pub fn is_song(&self) -> bool {
        match &self.content {
            Content::Known(film) => film.vision.is_none(),
            Content::Playing(player) => player.film().vision.is_none(),
            Content::Reading { .. } | Content::Failed(_) => {
                onyx_player::is_called_music(&self.path)
            }
        }
    }

    /// Stands still, for example because something else is played.
    pub fn pause(&mut self, cx: &mut Context<Self>) {
        match &mut self.content {
            Content::Playing(player) => player.pause(),
            Content::Reading { .. } | Content::Known(_) | Content::Failed(_) => {}
        }
        self.start = Start::WhenAsked;
        self.drive(cx);
    }

    fn player(&self) -> Option<&Player<Arc<RenderImage>>> {
        match &self.content {
            Content::Playing(player) => Some(player),
            Content::Reading { .. } | Content::Known(_) | Content::Failed(_) => None,
        }
    }

    fn player_mut(&mut self) -> Option<&mut Player<Arc<RenderImage>>> {
        match &mut self.content {
            Content::Playing(player) => Some(player),
            Content::Reading { .. } | Content::Known(_) | Content::Failed(_) => None,
        }
    }

    /// Changes something, and shows what comes of it.
    fn act(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Player<Arc<RenderImage>>)) {
        let before = self.picture();
        if let Some(player) = self.player_mut() {
            change(player);
        }
        self.exchange(before, cx);
        self.drive(cx);
    }

    fn picture(&self) -> Option<Arc<RenderImage>> {
        self.player()?.picture().cloned()
    }

    /// Takes a picture that is no longer shown from the graphics card.
    fn exchange(&self, before: Option<Arc<RenderImage>>, cx: &mut Context<Self>) {
        let now = self.picture();
        let is_same = match (&before, &now) {
            (Some(before), Some(now)) => Arc::ptr_eq(before, now),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        if is_same {
            return;
        }
        if let Some(before) = before {
            cx.drop_image(before, None);
        }
        cx.notify();
    }

    fn forget_pictures(&mut self, cx: &mut App) {
        let all = [self.picture(), self.cover.picture().cloned()];
        for picture in all.into_iter().flatten() {
            cx.drop_image(picture, None);
        }
        self.small.forget(cx);
    }
}

/// The largest picture that is worth its time: more than this takes 14 ms to draw, which is
/// longer than a frame of a fast screen (decision 0015).
const MOST: gpui_kit::Size<f32> = size(2560.0, 1440.0);
