//! Turns the pictures of the browser into ours, on a thread of its own, so that decoding
//! never holds up what the user does.

use std::collections::BTreeMap;
use std::io;
use std::sync::mpsc;
use std::thread;

use async_channel::Sender;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use image::ImageFormat;

use crate::browsing::{News, Picture, TabId};

/// A picture as it comes: a JPEG, written as text.
pub(super) type Sketch = (TabId, String);

/// Starts the thread. It ends when nobody has anything to paint.
pub(super) fn painter(news: Sender<(TabId, News)>) -> io::Result<mpsc::Sender<Sketch>> {
    let (sender, sketches) = mpsc::channel::<Sketch>();
    thread::Builder::new()
        .name("browser pictures".into())
        .spawn(move || {
            while let Ok(first) = sketches.recv() {
                // Only the last one of each tab is worth the time.
                let latest: BTreeMap<_, _> =
                    std::iter::once(first).chain(sketches.try_iter()).collect();
                for (tab, sketch) in latest {
                    let Some(picture) = decode(&sketch) else {
                        log::debug!("a picture of a page could not be read");
                        continue;
                    };
                    if news.send_blocking((tab, News::Drawn(picture))).is_err() {
                        return;
                    }
                }
            }
        })?;
    Ok(sender)
}

fn decode(sketch: &str) -> Option<Picture> {
    let bytes = STANDARD.decode(sketch).ok()?;
    let image = image::load_from_memory_with_format(&bytes, ImageFormat::Jpeg).ok()?;
    let mut image = image.into_rgba8();
    for pixel in image.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Picture {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    })
}
