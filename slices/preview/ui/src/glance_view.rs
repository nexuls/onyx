//! [`GlanceView`]: a picture, the beginning of a text, or what is in a folder. Only to
//! look at (PRV-01).
//!
//! What was shown stays until the next preview is there, so that nothing flashes while the
//! user walks through a folder.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    App, AppContext as _, Context, Entity, Pixels, ScrollHandle, SharedString, Size, Task, point,
    px, size,
};
use onyx_core::{AbsPath, Category};
use onyx_preview::{Control, Side, Summary};

use crate::bytes_view::BytesView;
use crate::document_view::DocumentView;
use crate::locked_view::LockedView;
use crate::office_view::{Making, OfficeView};
use crate::picture_view::{How, PictureView, Source};
use crate::table_view::TableView;
use crate::{ThumbnailModel, ViewerTool};

pub use self::table::GlanceEvent;

mod beginning;
mod office;
mod reading;
mod render;
mod table;
#[cfg(test)]
mod tests;

/// After this time the old preview would be taken for the new one.
const PATIENCE: Duration = Duration::from_millis(300);

/// Shows one thing at a time, in the width that it is given.
pub struct GlanceView {
    /// Without them, pictures have only an icon.
    pictures: Option<Entity<ThumbnailModel>>,
    /// For office documents, which take a while.
    making: Making,
    elsewhere: Option<Rc<ViewerTool>>,
    /// The spreadsheet that the user wants to see as pages.
    as_pages: Option<AbsPath>,
    /// The room it had last, and pixels of the screen for each of ours.
    room: Size<Pixels>,
    density: f32,
    shown: Shown,
    /// In a text.
    scroll: ScrollHandle,
    /// What was asked for last. It may not be on screen yet.
    subject: Option<AbsPath>,
    coming: Option<Coming>,
}

/// What is on screen.
enum Shown {
    /// Nothing was chosen yet.
    Nothing,
    Picture(Entity<PictureView>),
    Document(Entity<DocumentView>),
    /// A document that needs a password.
    Locked(Entity<LockedView>),
    /// An office document without its pages.
    Office(Entity<OfficeView>),
    Table(Entity<TableView>),
    Text(SharedString),
    Folder(Summary),
    Bytes(Entity<BytesView>),
    Icon {
        category: Category,
        /// For icon packs that have one for this type.
        name: SharedString,
        /// Why there is nothing better, if the file should have more.
        reason: Option<SharedString>,
        /// The file, if its bytes are all that can be shown of it.
        bytes: Option<AbsPath>,
    },
}

/// A preview on its way. Dropping it gives it up.
struct Coming {
    control: Option<Control>,
    _answer: Task<()>,
    /// Set when the content has told that a helper has to read the file.
    reading: Option<Task<()>>,
    _patience: Task<()>,
}

impl Drop for Coming {
    fn drop(&mut self) {
        if let Some(control) = &self.control {
            control.cancel();
        }
    }
}

impl GlanceView {
    /// Shows nothing yet.
    #[must_use]
    pub fn new(pictures: Option<Entity<ThumbnailModel>>) -> Self {
        Self {
            pictures,
            making: Making::default(),
            elsewhere: None,
            as_pages: None,
            room: size(px(300.0), px(400.0)),
            density: 1.0,
            shown: Shown::Nothing,
            scroll: ScrollHandle::new(),
            subject: None,
            coming: None,
        }
    }

    /// Begins to read this file or folder. Called again for the same one, it looks whether
    /// something has changed.
    pub fn show(&mut self, path: AbsPath, category: Category, cx: &mut Context<Self>) {
        let same = self.subject.as_ref() == Some(&path);
        if !same {
            self.scroll.set_offset(point(px(0.0), px(0.0)));
            self.as_pages.take_if(|it| *it != path);
        }
        self.subject = Some(path.clone());
        let icon = icon(&path, category);
        let patience = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(PATIENCE).await;
            if !same {
                let _ = view.update(cx, |view: &mut Self, cx| view.replace(icon(None), cx));
            }
        });
        let (control, answer) = match category {
            Category::Image => (None, self.read_picture(path, cx)),
            Category::Folder
            | Category::Audio
            | Category::Video
            | Category::Document
            | Category::Code
            | Category::Archive
            | Category::Other => {
                let (control, answer) = Self::read_beginning(path, category, cx);
                (Some(control), answer)
            }
        };
        self.coming = Some(Coming {
            control,
            _answer: answer,
            reading: None,
            _patience: patience,
        });
    }

    /// Shows nothing, and gives up what is on its way.
    pub fn forget(&mut self, cx: &mut Context<Self>) {
        (self.subject, self.coming) = (None, None);
        self.replace(Shown::Nothing, cx);
    }

    /// Whether everything that was asked for is on screen.
    #[must_use]
    pub fn is_settled(&self, cx: &App) -> bool {
        let is_there = match &self.shown {
            Shown::Bytes(bytes) => bytes.read(cx).is_settled(),
            Shown::Nothing
            // It draws its pages by itself, and has to be on screen for that.
            | Shown::Document(_)
            | Shown::Locked(_)
            | Shown::Office(_)
            | Shown::Table(_)
            | Shown::Picture(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Icon { .. } => true,
        };
        is_there && self.coming.is_none()
    }

    /// The same, and also the pages of a document that are in sight are drawn.
    #[must_use]
    pub fn is_drawn(&self, cx: &App) -> bool {
        let is_there = match &self.shown {
            Shown::Document(document) => document.read(cx).is_settled(),
            Shown::Office(office) => !office.read(cx).is_busy(),
            Shown::Nothing
            | Shown::Locked(_)
            | Shown::Table(_)
            | Shown::Picture(_)
            | Shown::Text(_)
            | Shown::Folder(_)
            | Shown::Bytes(_)
            | Shown::Icon { .. } => true,
        };
        is_there && self.is_settled(cx)
    }

    /// Shows the numbers that a file is made of.
    fn show_bytes(&mut self, path: AbsPath, cx: &mut Context<Self>) {
        let shown = Shown::Bytes(cx.new(|cx| BytesView::new(path, cx)));
        self.replace(shown, cx);
    }

    fn read_picture(&self, path: AbsPath, cx: &mut Context<Self>) -> Task<()> {
        let side = self.first_side();
        let icon = icon(&path, Category::Image);
        let answer = self.pictures.clone().and_then(|pictures| {
            let answer = pictures.update(cx, |model, _| model.read(path.clone(), side))?;
            Some((answer, Source { path, pictures }))
        });
        cx.spawn(async move |view, cx| {
            let (answer, source) = match answer {
                Some((answer, source)) => (answer.recv().await.ok(), Some(source)),
                None => (None, None),
            };
            // A new state of the same file is looked at like the one before.
            let how = view.read_with(cx, |view, cx| match (&view.shown, &source) {
                (Shown::Picture(before), Some(source)) => {
                    let before = before.read(cx);
                    if *before.path() == source.path {
                        before.how()
                    } else {
                        How::default()
                    }
                }
                _ => How::default(),
            });
            let how = how.unwrap_or_default();
            let answer = match answer {
                Some(Ok(decoded)) => {
                    let turned = cx.background_spawn(async move { decoded.turned(how.turn) });
                    Some(Ok(turned.await))
                }
                Some(Err(error)) => Some(Err(sentence(&error.to_string()))),
                None => None,
            };
            let _ = view.update(cx, |view, cx| {
                let shown = match (answer, source) {
                    (Some(Ok(decoded)), Some(source)) => {
                        PictureView::new(source, decoded, how, cx).map(Shown::Picture)
                    }
                    (Some(Err(reason)), _) => Some(icon(Some(reason))),
                    _ => None,
                };
                view.settle(shown.unwrap_or_else(|| icon(None)), cx);
            });
        })
    }

    /// Whether a photo lies or stands is known only after it was read. This is enough for
    /// one, and not far too much for the other.
    fn first_side(&self) -> Side {
        let shorter = f32::from(self.room.width.min(self.room.height));
        Side::new(pixels(shorter * self.density * 1.5))
    }

    /// The answer is there.
    fn settle(&mut self, shown: Shown, cx: &mut Context<Self>) {
        self.replace(shown, cx);
        self.coming = None;
    }

    fn replace(&mut self, shown: Shown, cx: &mut Context<Self>) {
        self.shown = shown;
        cx.notify();
    }
}

/// The icon of a file, once it is known why nothing else is shown.
fn icon(path: &AbsPath, category: Category) -> impl Fn(Option<SharedString>) -> Shown + use<> {
    let name = path.name().map(|name| name.display().to_string());
    let name = SharedString::from(name.unwrap_or_default());
    move |reason| Shown::Icon {
        category,
        name: name.clone(),
        reason,
        bytes: None,
    }
}

fn pixels(length: f32) -> u16 {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "too large numbers stop at the end"
    )]
    let pixels = length.ceil() as u16;
    pixels
}

/// Errors begin in lower case, to be part of a longer sentence.
pub(crate) fn sentence(error: &str) -> SharedString {
    let mut letters = error.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    let sentence: String = first.chain(letters).chain(['.']).collect();
    sentence.into()
}
