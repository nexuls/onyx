//! Small pictures of files in place of their icons (PRV-09).
//!
//! The app hands in where they come from, since this slice does not know. Only what is in
//! sight is asked for, and given up when it scrolls away.

use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::{App, Context, Pixels, RenderImage, Task, Window};
use onyx_browse::{Row, Rows};
use onyx_core::{AbsPath, Category, EntryKind, EntryName, LinkTarget};

use crate::BrowseView;

/// Which picture a tile or row needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureWanted {
    /// The file.
    pub path: AbsPath,
    /// When it was changed.
    pub modified: Option<SystemTime>,
    /// The square that the picture has to fit into, in pixels of the screen.
    pub side: u16,
}

/// What there is of a picture.
pub enum PictureFound {
    /// Here it is.
    Ready(Arc<RenderImage>),
    /// It is found once this is done. Dropping it gives the picture up.
    Coming(Task<()>),
    /// There is none, so the icon stays.
    Nothing,
}

/// Where pictures come from. It is asked in every frame, so it must not wait.
pub type Pictures = Rc<dyn Fn(PictureWanted, &mut App) -> PictureFound>;

/// What a view has asked for and not got yet.
#[derive(Default)]
pub(crate) struct Awaited {
    frame: u64,
    files: HashMap<EntryName, One>,
}

struct One {
    modified: Option<SystemTime>,
    side: u16,
    /// The last frame that had the file in sight.
    seen: u64,
    _task: Task<()>,
}

impl Awaited {
    /// To be called before each frame. Gives up what the last one did not show.
    pub(crate) fn next_frame(&mut self) {
        let last = self.frame;
        self.files.retain(|_, one| one.seen == last);
        self.frame += 1;
    }

    /// Gives up everything, because another folder is shown.
    pub(crate) fn clear(&mut self) {
        self.files.clear();
    }
}

impl BrowseView {
    /// Shows pictures from there, or only icons.
    pub fn set_pictures(&mut self, pictures: Option<Pictures>, cx: &mut Context<Self>) {
        self.pictures = pictures;
        self.awaited.clear();
        cx.notify();
    }

    /// The picture of a file, if it is there already. Else it is asked for.
    pub(crate) fn picture(
        &mut self,
        row: &Row,
        side: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let pictures = self.pictures.as_ref()?;
        if !may_have_picture(row) {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "tiles are small, and the cast stops at the limits"
        )]
        let side = (f32::from(side) * window.scale_factor()).ceil() as u16;
        let modified = row.modified;
        let frame = self.awaited.frame;
        if let Some(one) = self.awaited.files.get_mut(&row.name)
            && (one.modified, one.side) == (modified, side)
        {
            one.seen = frame;
            return None;
        }
        let path = self.folder().join(&row.name);
        let wanted = PictureWanted {
            path,
            modified,
            side,
        };
        let coming = match pictures(wanted, cx) {
            PictureFound::Ready(image) => return Some(image),
            PictureFound::Coming(coming) => coming,
            PictureFound::Nothing => return None,
        };
        let name = row.name.clone();
        let task = cx.spawn(async move |view, cx| {
            coming.await;
            // Fails when the view is gone.
            let _ = view.update(cx, |view, cx| {
                view.awaited.files.remove(&name);
                cx.notify();
            });
        });
        let one = One {
            modified,
            side,
            seen: frame,
            _task: task,
        };
        self.awaited.files.insert(row.name.clone(), one);
        None
    }

    /// The rows in a range, each with its picture.
    pub(crate) fn pictured(
        &mut self,
        range: std::ops::Range<usize>,
        side: Option<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<Option<Arc<RenderImage>>> {
        // Shares the list.
        let rows: Rows = self.rows().cloned().unwrap_or_default();
        let picture = |position| {
            let row = rows.get(position)?;
            self.picture(row, side?, window, cx)
        };
        range.map(picture).collect()
    }
}

/// Only by the name, since this is asked for every file in every frame.
fn may_have_picture(row: &Row) -> bool {
    let file = match row.kind {
        EntryKind::File { .. } | EntryKind::Link(LinkTarget::File { .. }) => true,
        EntryKind::Folder | EntryKind::Special | EntryKind::Unreadable | EntryKind::Link(_) => {
            false
        }
    };
    let is_pdf = || {
        let ending = Path::new(row.name.as_os_str()).extension();
        ending.is_some_and(|ending| ending.eq_ignore_ascii_case("pdf"))
    };
    file && (row.category == Category::Image || is_pdf())
}
