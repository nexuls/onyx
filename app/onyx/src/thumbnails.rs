//! Brings small pictures of files to the views that show them.
//!
//! The `preview` slice makes them and `browse` draws them, and neither knows the other.
//! All windows share one store of pictures.

use std::rc::Rc;

use gpui_kit::{App, AppContext as _, Entity, Global};
use onyx_browse_ui::{PictureFound, PictureWanted, Pictures};
use onyx_preview::{Reach, Side};
use onyx_preview_ui::{Found, ThumbnailModel, Wanted};

use crate::memory::Memory;

struct Shared(Entity<ThumbnailModel>);

impl Global for Shared {}

/// Has to come before the first folder is shown. Without it all files have icons.
pub(crate) fn init(memory: &Entity<Memory>, cx: &mut App) {
    let reach = memory.read(cx).preview().thumbnails;
    let model = cx.new(|_| ThumbnailModel::new(reach));
    cx.set_global(Shared(model));
}

/// Who has the pictures, also the large ones.
pub(crate) fn model(cx: &App) -> Option<Entity<ThumbnailModel>> {
    Some(cx.try_global::<Shared>()?.0.clone())
}

/// Where a view gets its pictures.
pub(crate) fn source(cx: &App) -> Option<Pictures> {
    let model = model(cx)?;
    Some(Rc::new(move |wanted, cx| {
        let PictureWanted {
            path,
            modified,
            side,
        } = wanted;
        let side = Side::new(side);
        let wanted = Wanted {
            path,
            modified,
            side,
        };
        match model.update(cx, |model, cx| model.find(&wanted, cx)) {
            Found::Ready(image) => PictureFound::Ready(image),
            Found::Coming(coming) => PictureFound::Coming(coming),
            Found::Nothing => PictureFound::Nothing,
        }
    }))
}

/// Shows pictures of other files from now on.
pub(crate) fn choose(reach: Option<Reach>, memory: &Entity<Memory>, cx: &mut App) {
    memory.update(cx, |memory, cx| {
        let mut settings = memory.preview();
        settings.thumbnails = reach;
        memory.remember_preview(settings, cx);
    });
    if let Some(model) = model(cx) {
        model.update(cx, |model, cx| model.choose(reach, cx));
        cx.refresh_windows();
    }
}
