//! The picture of a song, which stands where a film would be (PRV-07).

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, ImageSource, ObjectFit, Pixels, RenderImage, Stateful, Task, div, img, px,
};
use onyx_player::{Film, cover_of, decoder};
use onyx_ui::tokens::space;

use super::loading::to_image;
use super::{Extent, PlayerView};

/// As large as it gets, and as small as it is worth its room.
const LARGEST: Pixels = px(360.0);
const SMALLEST: Pixels = px(56.0);

/// The words below it, the controls, and as much above.
const BESIDE: Pixels = px(230.0);

/// The same in the small player, where only the controls are below it.
pub(super) const IN_CORNER: Pixels = px(68.0);

/// The cover of the song, once it was read.
#[derive(Default)]
pub(super) struct Cover {
    picture: Option<Arc<RenderImage>>,
    _reading: Option<Task<()>>,
}

impl Cover {
    /// Songs only. A film has something to see.
    pub(super) fn read(view: &PlayerView, film: &Arc<Film>, cx: &Context<PlayerView>) -> Self {
        if film.vision.is_some() {
            return Self::default();
        }
        let (path, film) = (view.path.clone(), Arc::clone(film));
        let room = f32::from(LARGEST) * view.density;
        let picture = cx.background_spawn(async move {
            let still = cover_of(&*decoder()?, &path, &film, (room, room))?;
            to_image(still.size, still.pixels)
        });
        let reading = cx.spawn(async move |view, cx| {
            let picture = picture.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                view.cover.picture = picture;
                cx.notify();
            });
        });
        Self {
            picture: None,
            _reading: Some(reading),
        }
    }

    pub(super) fn picture(&self) -> Option<&Arc<RenderImage>> {
        self.picture.as_ref()
    }
}

impl PlayerView {
    /// Nothing without a cover, or where it would be too small.
    pub(super) fn cover(&self) -> Option<Stateful<gpui_kit::Div>> {
        let picture = Arc::clone(self.cover.picture()?);
        let room = self.room.size;
        let beside = match self.extent {
            Extent::Small => IN_CORNER + space::SMALL,
            Extent::Inside | Extent::Theatre | Extent::Full => BESIDE,
        };
        let side = (room.height - beside).min(room.width * 0.7).min(LARGEST);
        let picture = img(ImageSource::Render(picture))
            .size_full()
            .rounded(px(10.0))
            .object_fit(ObjectFit::Contain);
        (side >= SMALLEST).then(|| div().id("cover").flex_none().size(side).child(picture))
    }
}
