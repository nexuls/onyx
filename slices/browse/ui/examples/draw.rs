//! Measures how long a folder takes to draw while its pane changes its width.
//!
//! That is what happens in every frame while the sidebar opens or a border is
//! dragged. Run it before and after a change to anything in a row:
//!
//! ```sh
//! cargo run -p onyx-browse-ui --example draw
//! ```

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, HeadlessAppContext, Pixels, Result, Window, WindowHandle, div, px, size,
};
use onyx_browse::ViewSettings;
use onyx_browse_ui::BrowseView;
use onyx_testkit::Tree;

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

fn main() -> Result<()> {
    let names: Vec<_> = (0..200)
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

    // Fills the caches first.
    median(&mut cx, window, 1.0)?;
    let still = median(&mut cx, window, 0.0)?;
    let moving = median(&mut cx, window, 1.7)?;
    println!("same width: {still:.2?}, new width: {moving:.2?}");
    Ok(())
}

/// The usual time for a frame when the width grows by `step` from one to the
/// next.
fn median(cx: &mut HeadlessAppContext, window: WindowHandle<Pane>, step: f32) -> Result<Duration> {
    let mut times = Vec::new();
    for _ in 0..5 {
        let mut width = px(460.0);
        for _ in 0..200 {
            width += px(step);
            window.update(cx, |pane, _, cx| {
                pane.width = width;
                cx.notify();
            })?;
            let time = cx.update_window(window.into(), |_, window, cx| {
                let start = Instant::now();
                window.draw(cx).clear(cx);
                start.elapsed()
            })?;
            times.push(time);
        }
    }
    times.sort_unstable();
    Ok(times[times.len() / 2])
}
