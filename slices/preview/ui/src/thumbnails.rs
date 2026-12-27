//! [`ThumbnailModel`]: the small pictures in memory, and the way to those that are not.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::{Context, RenderImage, Task};
use image::{Frame, RgbaImage};
use onyx_core::AbsPath;
use onyx_preview::{Picture, Previews, Reach, Settings, Side};

/// Bytes of pixels to keep. Enough for several screens of large tiles.
const ROOM: usize = 96 << 20;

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
    settings: Settings,
    maker: Maker,
    kept: HashMap<Wanted, Kept>,
    /// How much all of them take.
    bytes: usize,
    /// Counts questions, to know which pictures were not asked for lately.
    now: u64,
}

/// Who makes pictures.
#[derive(Default)]
enum Maker {
    /// Nobody has asked for a picture yet.
    #[default]
    Asleep,
    Awake(Previews),
    /// It could not be started, and would not start the next time.
    Missing,
}

impl Maker {
    fn awake(&mut self) -> Option<&Previews> {
        if matches!(self, Self::Asleep) {
            *self = Previews::start().map_or_else(
                |error| {
                    log::warn!("there are no previews: {error}");
                    Self::Missing
                },
                Self::Awake,
            );
        }
        match self {
            Self::Awake(previews) => Some(previews),
            Self::Asleep | Self::Missing => None,
        }
    }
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
    /// Shows pictures of the files that `settings` say.
    #[must_use]
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// What the user chose.
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }

    /// Changes which files get a picture. Files that got none are asked again.
    pub fn choose(&mut self, settings: Settings, cx: &mut Context<Self>) {
        self.settings = settings;
        self.kept.retain(|_, kept| kept.image.is_some());
        self.bytes = self.kept.values().map(Kept::bytes).sum();
        cx.notify();
    }

    /// Looks for a picture, and begins to make one if there is none. Never waits.
    pub fn find(&mut self, wanted: &Wanted, cx: &mut Context<Self>) -> Found {
        let Some(reach) = self.settings.thumbnails else {
            return Found::Nothing;
        };
        self.now += 1;
        if let Some(kept) = self.kept.get_mut(wanted) {
            kept.used = self.now;
            return kept.image.clone().map_or(Found::Nothing, Found::Ready);
        }
        self.make(wanted.clone(), reach, cx)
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

fn to_image(picture: Picture) -> Option<Arc<RenderImage>> {
    let size = picture.size();
    let pixels = RgbaImage::from_raw(size.width, size.height, picture.into_pixels())?;
    // GPUI wants blue first, which is how they come.
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext as _, TestAppContext};
    use onyx_preview::Size;

    use super::*;

    fn wanted(name: usize) -> Wanted {
        let path = std::env::temp_dir().join(name.to_string());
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
        let model = cx.new(|_| ThumbnailModel::default());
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
        let model = cx.new(|_| ThumbnailModel::default());
        model.update(cx, |model, cx| {
            model.keep(wanted(0), None, cx);
            model.keep(wanted(1), image(), cx);
            assert!(matches!(model.find(&wanted(0), cx), Found::Nothing));
            model.choose(Settings { thumbnails: None }, cx);
            assert!(matches!(model.find(&wanted(1), cx), Found::Nothing));
            assert_eq!(model.kept.len(), 1);
        });
    }
}
