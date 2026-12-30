//! Brings small pictures of files to the views that show them.
//!
//! The `preview` slice makes them and `browse` draws them, and neither knows the other.
//! All windows share one store of pictures.

use std::rc::Rc;

use gpui_kit::{App, AppContext as _, Entity, Global, Task};
use onyx_browse_ui::{PictureFound, PictureWanted, Pictures};
use onyx_editor::PictureSource;
use onyx_preview::{Origin, Reach, Side};
use onyx_preview_ui::{Found, ThumbnailModel, Wanted};
use onyx_ui::ActiveSettings as _;

struct Shared(Entity<ThumbnailModel>);

impl Global for Shared {}

/// Has to come before the first folder is shown. Without it all files have icons.
pub(crate) fn init(cx: &mut App) {
    let reach = cx.settings::<onyx_preview::Settings>().thumbnails;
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

/// Where a page of Markdown gets its pictures.
pub(crate) fn for_texts(cx: &App) -> Option<onyx_editor_ui::Pictures> {
    let model = model(cx)?;
    Some(Rc::new(move |source, cx| {
        let origin = match source {
            PictureSource::File(path) => Origin::File(path),
            PictureSource::Web(address) => Origin::Web(address),
            PictureSource::Within(bytes) => Origin::Bytes(bytes),
        };
        model.update(cx, |model, cx| model.read_from(origin, cx))
    }))
}

/// Lets the authors of commits have their pictures. These come from the web, so the same
/// program makes them as for files that nobody trusts.
pub(crate) fn show_faces(cx: &mut App) {
    let read: onyx_git_ui::ReadPicture = Rc::new(|bytes, cx| match model(cx) {
        Some(model) => model.update(cx, |model, cx| {
            model.read_from(Origin::Bytes(bytes.to_vec()), cx)
        }),
        None => Task::ready(None),
    });
    onyx_git_ui::show_faces(onyx_platform::cache_folder(), read, cx);
}

/// Shows pictures of other files from now on.
pub(crate) fn choose(reach: Option<Reach>, cx: &mut App) {
    if let Some(model) = model(cx) {
        model.update(cx, |model, cx| model.choose(reach, cx));
    }
}
