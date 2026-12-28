//! [`ThumbnailModel`]: the small pictures in memory, and the way to those that are not.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

use async_channel::Receiver;
use gpui_kit::{AppContext as _, Context, RenderImage, Task};
use onyx_core::AbsPath;
use onyx_preview::{Answer, Origin, Reach, Side, Urgency, has_thumbnail};

use crate::maker::{Maker, to_image};

/// Bytes of pixels to keep. Enough for several screens of large tiles.
const ROOM: usize = 96 << 20;

/// Wider than any text is shown.
const WIDEST: u16 = 1800;

/// A small picture of one state of a file.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Wanted {
    /// The file.
    pub path: AbsPath,
    /// When it was changed, so that a new state gets a new picture.
    pub modified: Option<SystemTime>,
    /// The square that the picture has to fit into, in pixels of the screen.
    pub side: Side,
}

/// What there is of a picture.
pub enum Found {
    /// Here it is.
    Ready(Arc<RenderImage>),
    /// Ask again once this is done. Dropping it gives the picture up.
    Coming(Task<()>),
    /// There is none.
    Nothing,
}

/// The small pictures of the whole app.
#[derive(Default)]
pub struct ThumbnailModel {
    /// Which files get one.
    reach: Option<Reach>,
    maker: Maker,
    kept: HashMap<Wanted, Kept>,
    /// How much all of them take.
    bytes: usize,
    /// Counts questions, to know which pictures were not asked for lately.
    now: u64,
}

struct Kept {
    /// `None` for a file without a picture.
    image: Option<Arc<RenderImage>>,
    used: u64,
}

impl Kept {
    fn bytes(&self) -> usize {
        let bytes = self.image.as_ref().and_then(|image| image.as_bytes(0));
        // The names count as well when there are many without a picture.
        bytes.map_or(0, <[u8]>::len) + 256
    }
}

impl ThumbnailModel {
    /// Shows pictures of the files within `reach`, or none at all.
    #[must_use]
    pub fn new(reach: Option<Reach>) -> Self {
        Self {
            reach,
            ..Self::default()
        }
    }

    /// Changes which files get a picture. Files that got none are asked again.
    pub fn choose(&mut self, reach: Option<Reach>, cx: &mut Context<Self>) {
        self.reach = reach;
        self.kept.retain(|_, kept| kept.image.is_some());
        self.bytes = self.kept.values().map(Kept::bytes).sum();
        cx.notify();
    }

    /// Looks for a picture, and begins to make one if there is none. Never waits.
    pub fn find(&mut self, wanted: &Wanted, cx: &mut Context<Self>) -> Found {
        let Some(reach) = self.reach else {
            return Found::Nothing;
        };
        if !has_thumbnail(&wanted.path) {
            return Found::Nothing;
        }
        self.now += 1;
        if let Some(kept) = self.kept.get_mut(wanted) {
            kept.used = self.now;
            return kept.image.clone().map_or(Found::Nothing, Found::Ready);
        }
        self.make(wanted.clone(), reach, cx)
    }

    /// Reads a single file that the user looks at, whatever was chosen for the small
    /// pictures. `None` if nobody can. Dropping the receiver gives it up.
    pub(crate) fn read(&mut self, path: AbsPath, side: Side) -> Option<Receiver<Answer>> {
        let previews = self.maker.awake()?;
        Some(previews.read(path, side, Urgency::Opened))
    }

    /// Reads a picture that a text shows. Whether it may is for the text to say. `None` inside if
    /// there is none. Dropping the task gives it up.
    pub fn read_from(
        &mut self,
        origin: Origin,
        cx: &mut Context<Self>,
    ) -> Task<Option<Arc<RenderImage>>> {
        let Some(previews) = self.maker.awake() else {
            return Task::ready(None);
        };
        let answer = previews.read_from(origin, Side::new(WIDEST));
        cx.background_spawn(async move {
            match answer.recv().await.ok()? {
                Ok(decoded) => to_image(decoded.in_own_size()),
                Err(error) => {
                    log::info!("a picture of a text is missing: {error}");
                    None
                }
            }
        })
    }

    /// The largest picture of a file that is in memory, for the time until it was read. Says
    /// as well whether that has all pixels of the file.
    pub(crate) fn largest(&self, path: &AbsPath) -> Option<(Arc<RenderImage>, bool)> {
        let of_it = self.kept.iter().filter(|(wanted, _)| wanted.path == *path);
        let images = of_it.filter_map(|(wanted, kept)| Some((wanted.side, kept.image.as_ref()?)));
        let (asked, image) = images.max_by_key(|(side, _)| side.get())?;
        let size = image.size(0);
        let longer = size.width.0.max(size.height.0);
        Some((Arc::clone(image), longer < i32::from(asked.get())))
    }

    fn make(&mut self, wanted: Wanted, reach: Reach, cx: &mut Context<Self>) -> Found {
        let Some(previews) = self.maker.awake() else {
            return Found::Nothing;
        };
        let answer = previews.thumbnail(wanted.path.clone(), wanted.side, reach);
        Found::Coming(cx.spawn(async move |model, cx| {
            let picture = answer.recv().await.ok().and_then(Result::ok);
            let image = picture.and_then(to_image);
            // Fails only while the app ends.
            let _ = model.update(cx, |model, cx| model.keep(wanted, image, cx));
        }))
    }

    fn keep(&mut self, wanted: Wanted, image: Option<Arc<RenderImage>>, cx: &mut Context<Self>) {
        let used = self.now;
        let new = Kept { image, used };
        self.bytes += new.bytes();
        let old = self.kept.insert(wanted, new);
        let mut gone: Vec<_> = old.into_iter().collect();
        if self.bytes > ROOM {
            // More than needed, so that this does not happen for each new picture.
            let mut oldest: Vec<_> = self.kept.iter().map(|(it, kept)| (kept.used, it)).collect();
            oldest.sort_unstable_by_key(|(used, _)| *used);
            let oldest: Vec<_> = oldest.into_iter().map(|(_, it)| it.clone()).collect();
            let mut released: usize = gone.iter().map(Kept::bytes).sum();
            for wanted in oldest {
                if self.bytes - released < ROOM / 4 * 3 {
                    break;
                }
                if let Some(kept) = self.kept.remove(&wanted) {
                    released += kept.bytes();
                    gone.push(kept);
                }
            }
        }
        self.bytes -= gone.iter().map(Kept::bytes).sum::<usize>();
        for image in gone.into_iter().filter_map(|kept| kept.image) {
            // The graphics card has a copy.
            cx.drop_image(image, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;
    use onyx_preview::{Picture, Size};

    use super::*;

    fn wanted(name: usize) -> Wanted {
        let path = std::env::temp_dir().join(format!("{name}.png"));
        Wanted {
            path: AbsPath::parse(path).unwrap(),
            modified: None,
            side: Side::new(1024),
        }
    }

    /// 4 MB of pixels.
    fn image() -> Option<Arc<RenderImage>> {
        let size = Size {
            width: 1024,
            height: 1024,
        };
        to_image(Picture::new(size, vec![7; 4 << 20])?)
    }

    #[gpui_kit::test]
    fn what_was_not_used_for_long_makes_room(cx: &mut TestAppContext) {
        let model = cx.new(|_| ThumbnailModel::new(Some(Reach::LocalDrives)));
        model.update(cx, |model, cx| {
            for name in 0..40 {
                model.keep(wanted(name), image(), cx);
                // The first is looked at all the time.
                assert!(matches!(model.find(&wanted(0), cx), Found::Ready(_)));
            }
            let bytes: usize = model.kept.values().map(Kept::bytes).sum();
            assert_eq!(bytes, model.bytes);
            assert!(bytes <= ROOM && model.kept.len() > 10);
            assert!(matches!(model.find(&wanted(39), cx), Found::Ready(_)));
            assert!(!model.kept.contains_key(&wanted(1)));
        });
    }

    #[gpui_kit::test]
    fn files_without_a_picture_are_asked_again_after_a_new_choice(cx: &mut TestAppContext) {
        let model = cx.new(|_| ThumbnailModel::new(Some(Reach::LocalDrives)));
        model.update(cx, |model, cx| {
            model.keep(wanted(0), None, cx);
            model.keep(wanted(1), image(), cx);
            assert!(matches!(model.find(&wanted(0), cx), Found::Nothing));
            model.choose(None, cx);
            assert!(matches!(model.find(&wanted(1), cx), Found::Nothing));
            assert_eq!(model.kept.len(), 1);
        });
    }
}
