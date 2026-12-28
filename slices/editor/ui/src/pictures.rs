//! Pictures in a Markdown text: where they come from, and for which files the user wants
//! them (PRV-05).
//!
//! Reading one from the web tells its owner that somebody has opened the text, so that waits
//! for a click, unless the settings have an answer for all files. That of a click is about
//! one file, and is forgotten when Onyx ends. Pictures on
//! this computer tell nobody, and are simply shown.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{App, Global, RenderImage, SharedString, Task};
use onyx_core::AbsPath;
use onyx_editor::{PictureSource, Settings, WebPictures};
use onyx_ui::ActiveSettings as _;

/// Reads a picture for a text. The app hands it in, since this slice trusts no picture and
/// cannot read one safely. Dropping the task gives the picture up.
pub type Pictures = Rc<dyn Fn(PictureSource, &mut App) -> Task<Option<Arc<RenderImage>>>>;

/// The files that may show their pictures from the web.
#[derive(Default)]
struct Wanted(HashSet<AbsPath>);

impl Global for Wanted {}

pub(crate) fn are_wanted(file: &AbsPath, cx: &App) -> bool {
    match cx.settings::<Settings>().web_pictures {
        WebPictures::Always => true,
        WebPictures::Never => false,
        WebPictures::Ask => {
            let wanted = cx.try_global::<Wanted>();
            wanted.is_some_and(|wanted| wanted.0.contains(file))
        }
    }
}

/// Whether the user may be asked about them.
pub(crate) fn may_be_offered(file: &AbsPath, cx: &App) -> bool {
    cx.settings::<Settings>().web_pictures == WebPictures::Ask && !are_wanted(file, cx)
}

pub(crate) fn want(file: AbsPath, cx: &mut App) {
    cx.default_global::<Wanted>().0.insert(file);
}

/// The pictures of one text, by the address in it.
#[derive(Default)]
pub(crate) struct Album(HashMap<SharedString, Drawn>);

pub(crate) enum Drawn {
    /// Dropping it gives the picture up.
    Coming {
        _reading: Task<()>,
    },
    Ready(Arc<RenderImage>),
    /// It cannot be read. The words for it are shown instead.
    Missing,
}

impl Album {
    pub(crate) fn get(&self, address: &SharedString) -> Option<&Drawn> {
        self.0.get(address)
    }

    pub(crate) fn put(&mut self, address: SharedString, drawn: Drawn) {
        self.0.insert(address, drawn);
    }

    /// Forgets all of them. The graphics card has a copy of each, which must go too.
    pub(crate) fn clear(&mut self, cx: &mut App) {
        for (_, drawn) in self.0.drain() {
            if let Drawn::Ready(image) = drawn {
                cx.drop_image(image, None);
            }
        }
    }
}
