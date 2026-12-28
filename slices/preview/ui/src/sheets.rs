//! [`Sheets`]: the pictures of pages that are near, and those on their way.
//!
//! A page has one picture of the whole. Very close, that would take hundreds of megabytes,
//! so it stays blurred there, and a second one shows the part in sight.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{App, Context, RenderImage, Task};
use onyx_preview::{Area, Document, PagePart, PageSize};

pub(crate) use self::paint::{on_page, picture, rounded_picture};
use self::parts::{around, covers, whole};
use crate::maker::to_image;

mod paint;
mod parts;

/// Pixels along the longer side of a whole page. One takes up to 27 MB.
const SHARPEST: f32 = 3072.0;
/// The same for a page of which a part is seen, below that.
const BLURRED: f32 = 1600.0;
/// Nothing is drawn while the hand still zooms.
const REST: Duration = Duration::from_millis(120);
/// Nor for pages that only fly by.
const PASSING: Duration = Duration::from_millis(40);

#[derive(Default)]
pub(crate) struct Sheets(BTreeMap<usize, Sheet>);

#[derive(Default)]
struct Sheet {
    whole: Option<Drawn>,
    close: Option<Drawn>,
    coming: Option<Coming>,
    /// It cannot be drawn, and is not asked for again.
    failed: bool,
}

/// A picture of a part of a page.
#[derive(Clone)]
pub(crate) struct Drawn {
    pub(crate) image: Arc<RenderImage>,
    pub(crate) part: PagePart,
    /// The file has changed since.
    is_old: bool,
}

/// Dropping it gives it up.
struct Coming {
    wanted: Wanted,
    _task: Task<()>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Wanted {
    Whole(PagePart),
    Close(PagePart),
}

impl Sheets {
    /// What there is of a page, from the lowest to the uppermost.
    pub(crate) fn drawn(&self, page: usize) -> Vec<Drawn> {
        let sheet = self.0.get(&page);
        let both = sheet.map(|it| [it.whole.clone(), it.close.clone()]);
        both.into_iter().flatten().flatten().collect()
    }

    pub(crate) fn has_failed(&self, page: usize) -> bool {
        self.0.get(&page).is_some_and(|it| it.failed)
    }

    pub(crate) fn is_settled(&self, page: usize) -> bool {
        let sheet = self.0.get(&page);
        sheet.is_some_and(|it| it.coming.is_none() && (it.failed || it.whole.is_some()))
    }

    /// Whether nothing is being drawn.
    pub(crate) fn is_quiet(&self) -> bool {
        self.0.values().all(|sheet| sheet.coming.is_none())
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// Everything has to be drawn again, and stays on screen until then.
    pub(crate) fn grow_old(&mut self) {
        for sheet in self.0.values_mut() {
            (sheet.coming, sheet.failed) = (None, false);
            for drawn in sheet.whole.iter_mut().chain(&mut sheet.close) {
                drawn.is_old = true;
            }
        }
    }

    /// Forgets all other pages.
    pub(crate) fn keep(&mut self, pages: &RangeInclusive<usize>, cx: &mut App) {
        self.0.retain(|page, sheet| {
            let stays = pages.contains(page);
            if !stays {
                sheet.forget(cx);
            }
            stays
        });
    }

    pub(crate) fn clear(&mut self, cx: &mut App) {
        for (_, mut sheet) in std::mem::take(&mut self.0) {
            sheet.forget(cx);
        }
    }
}

impl Sheet {
    fn forget(&mut self, cx: &mut App) {
        for drawn in self.whole.take().into_iter().chain(self.close.take()) {
            // The graphics card has a copy.
            cx.drop_image(drawn.image, None);
        }
    }

    /// What is missing to see a page sharply. `seen` is the part in sight, in points.
    fn missing(&self, size: PageSize, scale: f32, seen: Option<Area>) -> Option<Wanted> {
        if self.failed {
            return None;
        }
        let longer = size.width.max(size.height);
        let is_close = longer * scale > SHARPEST;
        let whole = whole(size, if is_close { BLURRED / longer } else { scale });
        let has = |drawn: &Option<Drawn>, fits: &dyn Fn(PagePart) -> bool| {
            let drawn = drawn.as_ref();
            drawn.is_some_and(|it| !it.is_old && fits(it.part))
        };
        if !has(&self.whole, &|part| part == whole) {
            return Some(Wanted::Whole(whole));
        }
        let seen = seen.filter(|_| is_close)?;
        let is_there = has(&self.close, &|part| covers(part, scale, seen));
        (!is_there).then(|| Wanted::Close(around(size, scale, seen)))
    }

    /// Whether what comes is what is missing now.
    fn waits_for(&self, missing: Wanted, scale: f32, seen: Option<Area>) -> bool {
        let coming = self.coming.as_ref().map(|it| it.wanted);
        match (coming, missing, seen) {
            (Some(Wanted::Close(part)), Wanted::Close(_), Some(seen)) => covers(part, scale, seen),
            (coming, missing, _) => coming == Some(missing),
        }
    }
}

/// What is wanted of a page.
#[derive(Clone, Copy)]
pub(crate) struct Wish {
    pub(crate) page: usize,
    /// Pixels of the screen for each point.
    pub(crate) scale: f32,
    /// The part in sight, in points.
    pub(crate) seen: Option<Area>,
}

impl Sheets {
    /// Has a page drawn, unless it is there or on its way. `find` leads back to these in
    /// the view that owns them.
    pub(crate) fn draw<V: 'static>(
        &mut self,
        document: &Rc<Document>,
        Wish { page, scale, seen }: Wish,
        find: fn(&mut V) -> &mut Self,
        cx: &Context<V>,
    ) {
        let Some(&size) = document.contents().pages.get(page) else {
            return;
        };
        let sheet = self.0.entry(page).or_default();
        let Some(wanted) = sheet.missing(size, scale, seen) else {
            sheet.coming = None;
            return;
        };
        if sheet.waits_for(wanted, scale, seen) {
            return;
        }
        let wait = if sheet.whole.is_some() { REST } else { PASSING };
        let part = match wanted {
            Wanted::Whole(part) | Wanted::Close(part) => part,
        };
        let document = Rc::downgrade(document);
        let task = cx.spawn(async move |view, cx| {
            cx.background_executor().timer(wait).await;
            let Some(answer) = document.upgrade().map(|it| it.part(page, part)) else {
                return;
            };
            let image = match answer.recv().await {
                Ok(Ok(picture)) => to_image(picture),
                Ok(Err(error)) => {
                    log::warn!("page {} could not be drawn: {error}", page + 1);
                    None
                }
                Err(_) => None,
            };
            let _ = view.update(cx, |view, cx| {
                find(view).take(page, wanted, image, cx);
                cx.notify();
            });
        });
        let task = Coming {
            wanted,
            _task: task,
        };
        sheet.coming = Some(task);
    }

    fn take(&mut self, page: usize, wanted: Wanted, image: Option<Arc<RenderImage>>, cx: &mut App) {
        let Some(sheet) = self.0.get_mut(&page) else {
            return;
        };
        sheet.coming = None;
        let Some(image) = image else {
            sheet.failed = true;
            return;
        };
        let (place, part) = match wanted {
            Wanted::Whole(part) => (&mut sheet.whole, part),
            Wanted::Close(part) => (&mut sheet.close, part),
        };
        let is_old = false;
        let new = Drawn {
            image,
            part,
            is_old,
        };
        let mut gone = vec![place.replace(new)];
        // Beside a new sharp page, the part would be from another time.
        if matches!(wanted, Wanted::Whole(_)) {
            gone.push(sheet.close.take());
        }
        for drawn in gone.into_iter().flatten() {
            cx.drop_image(drawn.image, None);
        }
    }
}

#[cfg(test)]
mod tests;
