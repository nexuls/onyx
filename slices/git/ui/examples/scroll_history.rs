//! Measures how long a history takes to draw while it is scrolled. Run it before and
//! after a change to anything that a frame does, with a repository that has many
//! branches:
//!
//! ```sh
//! cargo run --release -p onyx-git-ui --example scroll_history -- <folder>
//! ```

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    App, HeadlessAppContext, PlatformInput, Result, ScrollDelta, ScrollEvent, point, px, size,
};
use onyx_core::AbsPath;
use onyx_git::{Git, HistoryOf, Look};
use onyx_git_ui::HistoryView;

const FRAMES: usize = 600;

fn main() -> Result<()> {
    let folder = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let folder = AbsPath::parse(std::path::absolute(folder)?)?;
    let (sender, found) = std::sync::mpsc::channel();
    let _look = Look::start(folder, Arc::new(Git::find), move |found| {
        let _ = sender.send(found);
    });
    let Some((repository, _)) = found.recv()? else {
        println!("there is no repository");
        return Ok(());
    };

    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(onyx_ui::Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx: &mut App| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
    });
    let window = cx.open_window(size(px(1400.0), px(1000.0)), |window, cx| {
        cx.new(|cx| HistoryView::new(window, cx))
    })?;
    // Git runs on a real thread.
    cx.allow_parking();
    let start = Instant::now();
    window.update(&mut cx, |view, _, cx| {
        view.open(repository, HistoryOf::AllBranches, cx);
    })?;
    let mut is_empty = true;
    while !window.read_with(&cx, |view, _| view.is_settled())? {
        cx.run_until_parked();
        if is_empty && window.read_with(&cx, |view, _| view.count() > 0)? {
            cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))?;
            println!("first rows after {:.0?}", start.elapsed());
            is_empty = false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("all after {:.0?}", start.elapsed());

    println!("half of the frames, 99 of 100, and the slowest:");
    for (by, name) in [
        (0.0, "standing still"),
        (12.0, "slowly"),
        (900.0, "by pages"),
        (-2_500.0, "back, in leaps"),
    ] {
        let mut times = Vec::new();
        for _ in 0..FRAMES {
            window.update(&mut cx, |_, _, cx| cx.notify())?;
            times.push(cx.update_window(window.into(), |_, window, cx| {
                let start = Instant::now();
                let turned = ScrollEvent {
                    position: point(px(700.0), px(500.0)),
                    delta: ScrollDelta::Pixels(point(px(0.0), px(-by))),
                    ..ScrollEvent::default()
                };
                window.dispatch_event(PlatformInput::Scroll(turned), cx);
                window.draw(cx).clear(cx);
                start.elapsed()
            })?);
            cx.run_until_parked();
        }
        times.sort_unstable();
        let at = |share: usize| times[(times.len() - 1) * share / 100];
        let (half, most, all) = (at(50), at(99), at(100));
        println!("{name}: {half:.2?} {most:.2?} {all:.2?}");
    }
    Ok(())
}
