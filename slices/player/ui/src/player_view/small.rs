//! Small pictures of the places in a film, for the bar (PLY-03). Each is made when the
//! pointer first comes near it. Only one is made at a time, and always the one that is
//! wanted now: the pointer passes many that nobody waits for.

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, ImageSource, Pixels, RenderImage, Size, Task, black, div, img, px, size,
};
use onyx_player::{Stills, decoder, still_at};

use super::PlayerView;
use super::loading::to_image;

const LARGEST: Size<Pixels> = size(px(176.0), px(100.0));

/// Below this height of the player it would hide too much, or have no room.
const LOWEST: Pixels = px(240.0);

#[derive(Default)]
pub(super) struct Small {
    /// Nothing in a place where no picture could be read.
    made: BTreeMap<u32, Option<Arc<RenderImage>>>,
    wanted: Option<u32>,
    making: Option<Task<()>>,
}

impl Small {
    /// The one for a place, or else the nearest there is.
    fn near(&self, number: u32) -> Option<&Arc<RenderImage>> {
        let made = self
            .made
            .iter()
            .filter_map(|(at, it)| Some((at, it.as_ref()?)));
        made.min_by_key(|(at, _)| at.abs_diff(number))
            .map(|(_, it)| it)
    }

    /// Takes them from the graphics card.
    pub(super) fn forget(&mut self, cx: &mut App) {
        for picture in std::mem::take(&mut self.made).into_values().flatten() {
            cx.drop_image(picture, None);
        }
    }

    #[cfg(test)]
    pub(super) fn count(&self) -> usize {
        self.made.values().flatten().count()
    }
}

impl PlayerView {
    /// How large they are on screen. Nothing if there is no film, or no room.
    fn small_size(&self) -> Option<Size<Pixels>> {
        let whole = self.player()?.film().vision.as_ref()?.size;
        #[expect(clippy::cast_precision_loss, reason = "no film has millions of pixels")]
        let (width, height) = (whole.width() as f32, whole.height() as f32);
        let scale = (f32::from(LARGEST.width) / width).min(f32::from(LARGEST.height) / height);
        (self.room.size.height >= LOWEST).then(|| size(px(width * scale), px(height * scale)))
    }

    /// The pointer is on a part of the bar.
    pub(super) fn want_small(&mut self, part: f32, cx: &Context<Self>) {
        let all = self.player().and_then(|player| player.film().duration);
        if let Some(all) = all.filter(|_| self.small_size().is_some()) {
            self.small.wanted = Some(Stills::of(all).number(all.mul_f32(part)));
            self.make_small(cx);
        }
    }

    fn make_small(&mut self, cx: &Context<Self>) {
        let small = &self.small;
        let wanted = small.wanted.filter(|it| !small.made.contains_key(it));
        let (None, Some(number)) = (&small.making, wanted) else {
            return;
        };
        let Some(film) = self.player().map(|player| Arc::clone(player.film())) else {
            return;
        };
        let place = Stills::of(film.duration.unwrap_or_default()).place(number);
        let path = self.path.clone();
        let room = LARGEST.map(|side| f32::from(side) * self.density);
        let picture = cx.background_spawn(async move {
            let still = still_at(
                &*decoder()?,
                (&path, &film),
                place,
                (room.width, room.height),
            );
            let still = still.inspect_err(|why| log::debug!("no small picture: {why}"));
            still.ok().and_then(|it| to_image(it.size, it.pixels))
        });
        self.small.making = Some(cx.spawn(async move |view, cx| {
            let picture = picture.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                view.small.made.insert(number, picture);
                view.small.making = None;
                view.make_small(cx);
                cx.notify();
            });
        }));
    }

    /// The picture for a part of the film, in a box that is there before it.
    pub(super) fn small_picture(&self, part: f32) -> Option<impl IntoElement + use<>> {
        let taken = self.small_size()?;
        let all = self.player()?.film().duration?;
        let near = self.small.near(Stills::of(all).number(all.mul_f32(part)));
        let picture = near.map(|picture| img(ImageSource::Render(Arc::clone(picture))).size_full());
        let frame = div()
            .w(taken.width)
            .h(taken.height)
            .bg(black())
            .rounded(px(4.0))
            .overflow_hidden();
        Some(frame.children(picture))
    }
}
