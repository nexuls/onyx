//! Measures how long a folder with 100,000 files takes to draw, as rows and as
//! tiles, and also with a mark of version control or a small picture on each of them.
//!
//! A new width in every frame is what happens while the sidebar opens or a border
//! is dragged. Run it before and after a change to anything in a row or tile:
//!
//! ```sh
//! cargo run --release -p onyx-browse-ui --example draw
//! ```

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, HeadlessAppContext, Keystroke, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point, RenderImage, Result, ScrollDelta,
    ScrollEvent, Window, WindowHandle, div, point, px, size,
};
use image::{Frame, Rgba, RgbaImage};
use onyx_browse::{Layout, ViewSettings};
use onyx_browse_ui::{BrowseView, PictureFound, Pictures};
use onyx_core::{Mark, MarkedPaths, Marks};
use onyx_testkit::Tree;

const FILES: usize = 100_000;
const FRAMES: u16 = 600;

/// A pane of a certain width.
struct Pane {
    view: Entity<BrowseView>,
    width: Pixels,
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(self.width).h_full().child(self.view.clone())
    }
}

/// What changes from one frame to the next.
#[derive(Clone, Copy)]
enum Change {
    Nothing,
    /// The pane grows.
    Width,
    /// The wheel turns this far.
    Scroll(Pixels),
    /// The pointer moves with its button held. On a chosen file it carries that,
    /// and elsewhere it draws a band around files.
    Drag {
        chosen: bool,
    },
    /// An arrow key is held.
    Step,
}

fn main() -> Result<()> {
    let names: Vec<_> = (0..FILES)
        .map(|number| format!("a file with a longer name {number}.png"))
        .collect();
    let tree = Tree::new(&names.iter().map(String::as_str).collect::<Vec<_>>());

    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(onyx_ui::Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx: &mut App| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        onyx_browse_ui::init(cx);
    });
    let window = cx.open_window(size(px(900.0), px(1000.0)), |window, cx| {
        let view =
            cx.new(|cx| BrowseView::new(tree.path(), None, ViewSettings::default(), window, cx));
        let width = px(600.0);
        cx.new(|_| Pane { view, width })
    })?;
    // The folder is listed on a real thread.
    cx.allow_parking();
    while !window.read_with(&cx, |pane, cx| pane.view.read(cx).is_settled())? {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(5));
    }

    println!("half of the frames, 99 of 100, and the slowest:");
    let changes = names
        .iter()
        .map(|name| (Path::new(name), Some(Mark::Changed)));
    let marks = Marks::new(MarkedPaths::new(changes).into(), tree.path(), "".into());
    let rounds = [
        (Layout::List, None, false),
        (Layout::List, Some(&marks), false),
        (Layout::List, None, true),
        (Layout::Grid, None, false),
        (Layout::Grid, Some(&marks), false),
        (Layout::Grid, None, true),
    ];
    for (layout, marks, pictured) in rounds {
        window.update(&mut cx, |pane, _, cx| {
            let settings = ViewSettings {
                layout,
                ..ViewSettings::default()
            };
            pane.view.update(cx, |view, cx| {
                view.show_as(settings, cx);
                view.set_marks(marks.cloned(), cx);
                view.set_pictures(pictured.then(pictures), cx);
            });
        })?;
        let marked = match (marks, pictured) {
            (Some(_), _) => " with marks",
            (None, true) => " with pictures",
            (None, false) => "",
        };
        // Fills the caches first.
        measure(&mut cx, window, Change::Nothing)?;
        for (name, change) in [
            ("nothing changes", Change::Nothing),
            ("a new width", Change::Width),
            ("scrolling slowly", Change::Scroll(px(12.0))),
            ("scrolling by pages", Change::Scroll(px(900.0))),
            ("drawing a band", Change::Drag { chosen: false }),
            ("carrying a file", Change::Drag { chosen: true }),
            ("holding an arrow key", Change::Step),
        ] {
            let times = measure(&mut cx, window, change)?;
            let at = |share: usize| times[(times.len() - 1) * share / 100];
            let (half, most, all) = (at(50), at(99), at(100));
            println!("{layout:?}{marked}, {name}: {half:.2?} {most:.2?} {all:.2?}");
        }
    }
    Ok(())
}

/// A picture for each file, made at once. The last few hundred are kept, so scrolling by
/// pages always brings new ones to the graphics card.
fn pictures() -> Pictures {
    let kept = RefCell::new(HashMap::new());
    Rc::new(move |wanted, cx| {
        let mut kept = kept.borrow_mut();
        if kept.len() > 400 {
            for (_, image) in kept.drain() {
                cx.drop_image(image, None);
            }
        }
        let make = || {
            let side = u32::from(wanted.side);
            let pixels = RgbaImage::from_pixel(side, side * 2 / 3, Rgba([90, 120, 200, 255]));
            Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
        };
        PictureFound::Ready(kept.entry(wanted.path).or_insert_with(make).clone())
    })
}

/// The times of many frames, sorted.
fn measure(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Pane>,
    change: Change,
) -> Result<Vec<Duration>> {
    let from = point(px(250.0), px(400.0));
    if let Change::Drag { chosen } = change {
        press(cx, window, from)?;
        if chosen {
            release(cx, window, from)?;
            press(cx, window, from)?;
        }
    }
    let down = Keystroke::parse("down")?;
    let mut times = Vec::new();
    for frame in 0..FRAMES {
        window.update(cx, |pane, _, cx| {
            if matches!(change, Change::Width) {
                pane.width = px(460.0) + px(1.7) * f32::from(frame % 200);
            }
            cx.notify();
        })?;
        let time = cx.update_window(window.into(), |_, window, cx| {
            let start = Instant::now();
            if let Change::Scroll(by) = change {
                let turned = ScrollEvent {
                    position: point(px(200.0), px(500.0)),
                    delta: ScrollDelta::Pixels(point(px(0.0), -by)),
                    ..ScrollEvent::default()
                };
                window.dispatch_event(PlatformInput::Scroll(turned), cx);
            }
            if matches!(change, Change::Drag { .. }) {
                // Down over many files, and not near the edges, where it scrolls.
                let way = px(1.7) * f32::from(frame % 200);
                let moved = MouseMoveEvent {
                    position: from + point(way * 0.5, way),
                    pressed_button: Some(MouseButton::Left),
                    ..MouseMoveEvent::default()
                };
                window.dispatch_event(PlatformInput::MouseMove(moved), cx);
            }
            if matches!(change, Change::Step) {
                window.dispatch_keystroke(down.clone(), cx);
            }
            window.draw(cx).clear(cx);
            start.elapsed()
        })?;
        times.push(time);
    }
    if matches!(change, Change::Drag { .. }) {
        release(cx, window, from)?;
    }
    if matches!(change, Change::Step) {
        // Without the focus the keys would go nowhere, and that is fast.
        let chosen = window.read_with(cx, |pane, cx| pane.view.read(cx).chosen())?;
        let last = chosen.as_ref().map(onyx_core::NonEmpty::first);
        println!("the arrow came to {last:?}");
    }
    times.sort_unstable();
    Ok(times)
}

fn press(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Pane>,
    position: Point<Pixels>,
) -> Result<()> {
    let event = MouseDownEvent {
        position,
        click_count: 1,
        ..MouseDownEvent::default()
    };
    send(cx, window, PlatformInput::MouseDown(event))
}

fn release(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Pane>,
    position: Point<Pixels>,
) -> Result<()> {
    let event = MouseUpEvent {
        position,
        click_count: 1,
        ..MouseUpEvent::default()
    };
    send(cx, window, PlatformInput::MouseUp(event))
}

fn send(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Pane>,
    event: PlatformInput,
) -> Result<()> {
    cx.update_window(window.into(), |_, window, cx| {
        window.dispatch_event(event, cx);
        window.draw(cx).clear(cx);
    })
}
