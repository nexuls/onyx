//! The pictures of a text. Each is read when it comes into sight, and kept until the text
//! is closed.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::text::TextViewState;
use gpui_kit::{App, Context, ImageCacheError, RenderImage, SharedString, Task};
use onyx_preview::Side;

use super::ProseView;
use crate::maker::to_image;

/// Pixels of the longer side. The page is not wider, even on a fine screen.
const SIDE: u16 = 1720;

/// Nothing while the picture is on its way.
pub(super) type Drawing = Option<Result<Arc<RenderImage>, ImageCacheError>>;

/// By the address in the text.
#[derive(Default)]
pub(super) struct Album(HashMap<SharedString, Drawn>);

enum Drawn {
    /// Dropping it gives the picture up.
    Coming {
        _reading: Task<()>,
    },
    Ready(Arc<RenderImage>),
    /// It cannot be read. The words for it are shown instead.
    Missing,
}

impl Album {
    /// Forgets all of them. The graphics card has a copy of each, which must go too.
    pub(super) fn clear(&mut self, cx: &mut App) {
        for (_, drawn) in self.0.drain() {
            if let Drawn::Ready(image) = drawn {
                cx.drop_image(image, None);
            }
        }
    }
}

impl ProseView {
    /// Asked in every frame that has the picture in sight, so it never waits.
    pub(super) fn picture(&mut self, address: &SharedString, cx: &mut Context<Self>) -> Drawing {
        match self.album.0.get(address) {
            Some(Drawn::Ready(image)) => return Some(Ok(Arc::clone(image))),
            Some(Drawn::Coming { .. }) => return None,
            Some(Drawn::Missing) => return Some(Err(missing())),
            None => {}
        }
        let Some(answer) = self.prose.picture(address, Side::new(SIDE)) else {
            self.album.0.insert(address.clone(), Drawn::Missing);
            return Some(Err(missing()));
        };
        let name = address.clone();
        let reading = cx.spawn(async move |view, cx| {
            let answer = answer.recv().await;
            let image = match answer {
                Ok(Ok(decoded)) => to_image(decoded.picture),
                Ok(Err(error)) => {
                    log::info!("a picture in a text cannot be shown: {error}");
                    None
                }
                Err(_) => None,
            };
            let _ = view.update(cx, |view: &mut Self, cx| {
                let drawn = image.map_or(Drawn::Missing, Drawn::Ready);
                view.album.0.insert(name, drawn);
                view.page
                    .update(cx, TextViewState::invalidate_inline_layout);
                cx.notify();
            });
        });
        let coming = Drawn::Coming { _reading: reading };
        self.album.0.insert(address.clone(), coming);
        None
    }
}

/// Shows the words of a picture in its place, so nobody reads this.
pub(super) fn missing() -> ImageCacheError {
    ImageCacheError::Asset("not shown".into())
}
