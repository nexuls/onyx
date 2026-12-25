//! Measures how long a folder with 100,000 files takes to draw, as rows and as
//! tiles.
//!
//! A new width in every frame is what happens while the sidebar opens or a border
//! is dragged. Run it before and after a change to anything in a row or tile:
//!
//! ```sh
//! cargo run --release -p onyx-browse-ui --example draw
//! ```

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, HeadlessAppContext, Pixels, PlatformInput, Result, ScrollDelta,
    ScrollEvent, Window, WindowHandle, div, point, px, size,
};
use onyx_browse::{Layout, ViewSettings};
use onyx_browse_ui::BrowseView;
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
}

fn main() -> Result<()> {
    let names: Vec<_> = (0..FILES)
        .map(|number| format!("a file with a longer name {number}.txt"))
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
    for layout in [Layout::List, Layout::Grid] {
        window.update(&mut cx, |pane, _, cx| {
            let settings = ViewSettings {
                layout,
                ..ViewSettings::default()
            };
            pane.view.update(cx, |view, cx| view.show_as(settings, cx));
        })?;
        // Fills the caches first.
        measure(&mut cx, window, Change::Nothing)?;
        for (name, change) in [
            ("nothing changes", Change::Nothing),
            ("a new width", Change::Width),
            ("scrolling slowly", Change::Scroll(px(12.0))),
            ("scrolling by pages", Change::Scroll(px(900.0))),
        ] {
            let times = measure(&mut cx, window, change)?;
            let at = |share: usize| times[(times.len() - 1) * share / 100];
            let (half, most, all) = (at(50), at(99), at(100));
            println!("{layout:?}, {name}: {half:.2?} {most:.2?} {all:.2?}");
        }
    }
    Ok(())
}

/// The times of many frames, sorted.
fn measure(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Pane>,
    change: Change,
) -> Result<Vec<Duration>> {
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
            window.draw(cx).clear(cx);
            start.elapsed()
        })?;
        times.push(time);
    }
    times.sort_unstable();
    Ok(times)
}
