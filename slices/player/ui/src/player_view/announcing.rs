//! Tells the desktop what is played, and does what its media controls want (PLY-11).

use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::*;
use gpui_kit::{Context, Task};
use image::{ImageFormat, RgbaImage};
use onyx_core::AbsPath;
use onyx_player::now_playing::{Motion, Now, Piece, Wish};
use onyx_player::{Film, Speed, State, Still, Volume, Way, cover_of, decoder, still_at};

use super::{PlayerEvent, PlayerView};
use crate::habits;

/// As large as desktops show it on a sharp screen.
const ROOM: (f32, f32) = (512.0, 512.0);

/// The first pictures of most films are black, and the last ones would tell too much.
const PART: u32 = 10;

/// The picture on the media controls. It is made when the film is first played.
#[derive(Default)]
pub(super) enum Poster {
    #[default]
    NotAsked,
    Coming {
        _making: Task<()>,
    },
    Made(Option<Arc<[u8]>>),
}

impl PlayerView {
    /// Says how things are, if this is the one that is heard. May be called often.
    pub(super) fn announce(&mut self, cx: &mut Context<Self>) {
        if habits::playing(cx).as_ref() != Some(&cx.entity()) {
            return;
        }
        if let Some(now) = self.now(cx) {
            habits::tell(now, cx);
            self.make_poster(cx);
        }
    }

    /// Nothing until the film is read.
    fn now(&self, cx: &Context<Self>) -> Option<Now> {
        let player = self.player()?;
        let film = player.film();
        let motion = match player.state() {
            State::Playing | State::Waiting => Motion::Playing,
            State::Paused | State::Cut => Motion::Paused,
            State::Ended | State::Failed => Motion::Ended,
        };
        let volume = habits::now(cx).volume;
        let hundredths = if volume.is_silent() {
            0
        } else {
            volume.hundredths()
        };
        Some(Now {
            piece: Piece {
                path: self.path.clone(),
                title: self.title().to_string(),
                artist: film.artist.clone(),
                album: film.album.clone(),
                length: film.duration,
                picture: match &self.poster {
                    Poster::Made(picture) => picture.clone(),
                    Poster::NotAsked | Poster::Coming { .. } => None,
                },
            },
            motion,
            place: player.place(),
            speed: player.speed().factor(),
            volume: f64::from(hundredths) / 100.0,
            at_end: habits::now(cx).at_end.into(),
            has_previous: self.beside(Way::Back).is_some(),
            has_next: self.beside(Way::On).is_some(),
        })
    }

    fn make_poster(&mut self, cx: &Context<Self>) {
        let film = self.player().map(|player| Arc::clone(player.film()));
        let (Poster::NotAsked, Some(film)) = (&self.poster, film) else {
            return;
        };
        let path = self.path.clone();
        let made = cx.background_spawn(async move { png(&path, &film) });
        self.poster = Poster::Coming {
            _making: cx.spawn(async move |view, cx| {
                let made = made.await;
                // Fails when the view is gone.
                let _ = view.update(cx, |view, cx| {
                    view.poster = Poster::Made(made);
                    view.announce(cx);
                });
            }),
        };
    }

    /// Does what somebody wants who uses the controls of the desktop.
    pub(crate) fn grant(&mut self, wish: Wish, cx: &mut Context<Self>) {
        match wish {
            Wish::Play => self.play(cx),
            Wish::Pause => self.pause(cx),
            Wish::Toggle => self.toggle_play(cx),
            Wish::Stop => {
                self.pause(cx);
                self.go(cx, |player| player.seek(Duration::ZERO));
            }
            Wish::Next => self.go_beside(Way::On, cx),
            Wish::Previous => self.go_beside(Way::Back, cx),
            Wish::JumpBy(seconds) => self.go(cx, |player| player.seek_by(seconds)),
            Wish::GoTo(place) => self.go(cx, |player| player.seek(place)),
            Wish::Volume(part) => {
                #[expect(clippy::cast_possible_truncation, reason = "it lies between 0 and 1")]
                self.set_volume(Volume::at(part as f32), cx);
            }
            Wish::Speed(factor) => self.set_speed(Speed::near(factor), cx),
            Wish::AtEnd(at_end) => self.set_end(at_end.into(), cx),
            Wish::Show => cx.emit(PlayerEvent::LookWanted),
        }
    }
}

/// The cover of a song, or a picture from the film. Blocks for a part of a second.
fn png(path: &AbsPath, film: &Film) -> Option<Arc<[u8]>> {
    let decoder = decoder()?;
    let still = if film.vision.is_some() {
        let place = film.duration.unwrap_or_default() / PART;
        let still = still_at(&*decoder, (path, film), place, ROOM);
        still
            .inspect_err(|why| log::debug!("no picture for the desktop: {why}"))
            .ok()?
    } else {
        cover_of(&*decoder, path, film, ROOM)?
    };
    let Still { size, mut pixels } = still;
    // They come with blue first.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let picture = RgbaImage::from_raw(size.width(), size.height(), pixels)?;
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, ImageFormat::Png).ok()?;
    Some(bytes.into_inner().into())
}
