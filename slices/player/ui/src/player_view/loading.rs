//! Reads a file, and gives it to a [`Player`] once its size on screen is known.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Bounds, Context, Pixels, RenderImage, SharedString, Window};
use image::{Frame, RgbaImage};
use onyx_core::AbsPath;
use onyx_player::awake::keep_awake;
use onyx_player::{Film, Look, Make, Output, PlayError, Player, Size, State, decoder};

use super::cover::Cover;
use super::{Content, MOST, PlayerView, Start};
use crate::habits;

/// The decoder begins anew for another size, so not while the user still pulls.
const REST: Duration = Duration::from_millis(200);

impl PlayerView {
    pub(super) fn read(path: &AbsPath, cx: &Context<Self>) -> Content {
        let path = path.clone();
        let film =
            cx.background_spawn(async move { decoder().ok_or(PlayError::NoProgram)?.film(&path) });
        let reading = cx.spawn(async move |view, cx| {
            let film = film.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                view.content = match film {
                    Ok(film) => Content::Known(Arc::new(film)),
                    Err(error) => Content::Failed(words(&error)),
                };
                view.begin(cx);
                cx.notify();
            });
        });
        Content::Reading { _reading: reading }
    }

    /// The room was measured, which happens in every frame.
    pub(super) fn measured(
        &mut self,
        room: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let density = window.scale_factor();
        #[expect(clippy::float_cmp, reason = "it is the same number, or another screen")]
        let is_same = self.room.size == room.size && self.density == density;
        (self.room, self.density) = (room, density);
        if is_same {
            return;
        }
        // The picture is placed by it, in the next frame.
        cx.notify();
        if self.player().is_none() {
            self.begin(cx);
            return;
        }
        self.resizing = Some(cx.spawn(async move |view, cx| {
            cx.background_executor().timer(REST).await;
            let _ = view.update(cx, |view, cx| {
                let film = view.player().map(|player| Arc::clone(player.film()));
                if let Some(size) = film.and_then(|film| view.size_of(&film)) {
                    view.act(cx, |player| player.set_size(size));
                }
            });
        }));
    }

    /// How large the pictures have to be here. Music has none, so any size will do.
    fn size_of(&self, film: &Film) -> Option<Size> {
        let Some(vision) = &film.vision else {
            return Size::new(2, 2);
        };
        let (width, height) = (self.room.size.width, self.room.size.height);
        if width <= Pixels::ZERO || height <= Pixels::ZERO {
            return None;
        }
        let across = (f32::from(width) * self.density).min(MOST.width);
        let down = (f32::from(height) * self.density).min(MOST.height);
        Some(vision.size.within((across, down)))
    }

    /// Makes the player as soon as everything for it is known.
    fn begin(&mut self, cx: &mut Context<Self>) {
        let Content::Known(film) = &self.content else {
            return;
        };
        let Some((size, decoder)) = self.size_of(film).zip(decoder()) else {
            return;
        };
        let look = Look {
            size,
            speed: self.speed,
            volume: habits::now(cx).volume,
            loudness: habits::now(cx).loudness,
        };
        let from = self.left_at(film.duration, cx);
        let source = (decoder, self.path.clone(), Arc::clone(film));
        let make: Make<Arc<RenderImage>> = Arc::new(to_image);
        self.cover = Cover::read(self, film, cx);
        let player = Player::new(source, make, look, Output::usual(), from);
        self.noted = from;
        self.content = Content::Playing(Box::new(player));
        self.look_for_words(cx);
        match self.start {
            Start::AtOnce => {
                self.play(cx);
                self.show_controls(cx);
            }
            Start::WhenAsked => self.drive(cx),
        }
    }

    /// Plays, and lets whatever else plays stop.
    pub(super) fn play(&mut self, cx: &mut Context<Self>) {
        if let Some(other) = habits::take_over(&cx.entity(), cx) {
            // Later, since that one may be what has just called this.
            cx.defer(move |cx| other.update(cx, PlayerView::pause));
        }
        let (volume, loudness) = (habits::now(cx).volume, habits::now(cx).loudness);
        self.open_words(cx);
        self.act(cx, |player| {
            player.set_volume(volume);
            player.set_loudness(loudness);
            player.play();
        });
    }

    /// The screen stays on while a film plays. Music needs none.
    pub(super) fn keep_awake(&mut self, cx: &Context<Self>) {
        let is_watched = self.player().is_some_and(|player| {
            player.film().vision.is_some()
                && matches!(player.state(), State::Playing | State::Waiting)
        });
        if !is_watched {
            self.awake = None;
        } else if self.awake.is_none() && Output::usual() == Output::Loudspeaker {
            self.awake = Some(cx.background_spawn(async move {
                let hold = keep_awake("A film is playing");
                hold.inspect_err(|error| log::info!("the screen may go dark: {error}"))
                    .ok()
            }));
        }
    }

    /// Why nothing is played, for the user.
    pub(super) fn problem(&self) -> Option<SharedString> {
        match &self.content {
            Content::Failed(words) => Some(words.clone()),
            Content::Playing(player) => player.error().map(words),
            Content::Reading { .. } | Content::Known(_) => None,
        }
    }
}

pub(super) fn to_image(size: Size, pixels: Vec<u8>) -> Option<Arc<RenderImage>> {
    let pixels = RgbaImage::from_raw(size.width(), size.height(), pixels)?;
    // GPUI wants blue first, which is how they come.
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

fn words(error: &PlayError) -> SharedString {
    match error {
        PlayError::NoProgram => {
            "Films and music need FFmpeg, which is not installed on this computer.".into()
        }
        PlayError::Closed(_) => "The file cannot be opened.".into(),
        PlayError::Unreadable(_) => "The file cannot be read.".into(),
        PlayError::Nothing => {
            "There is nothing to play in this file, or it is not complete.".into()
        }
        PlayError::Unknown(codec) => {
            format!("The installed FFmpeg cannot read the format “{codec}”.").into()
        }
        PlayError::Damaged => "The file is damaged, and cannot be played.".into(),
    }
}
