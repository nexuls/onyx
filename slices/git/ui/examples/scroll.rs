//! Measures how long a diff of 50,000 lines takes to draw while it is scrolled. Run it
//! before and after a change to anything that a frame does:
//!
//! ```sh
//! cargo run --release -p onyx-git-ui --example scroll
//! ```

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::*;
use gpui_kit::{
    App, HeadlessAppContext, PlatformInput, Result, ScrollDelta, ScrollEvent, WindowHandle, point,
    px, size,
};
use onyx_git::{Columns, Comparison, Diff, DiffOf, Git, Look, Looks, Repository};
use onyx_git_ui::{Arrangement, DiffView};
use onyx_testkit::Repo;
use onyx_ui::change_settings;

const FILES: usize = 25;
/// Each of them is removed and added again, so there are twice as many in the diff.
const LINES: usize = 1_000;
const FRAMES: usize = 600;

fn main() -> Result<()> {
    let repo = Repo::new();
    let write = |value: &str| {
        for file in 0..FILES {
            let line = |line| format!("    let name_{line} = call(\"{value}\", {line}); // why\n");
            let lines: Vec<_> = (0..LINES).map(line).collect();
            repo.write(&format!("src/file_{file}.rs"), &lines.concat());
        }
    };
    write("old");
    repo.commit("First");
    write("new");
    let git = Git::find().map(|git| git.with_users_settings(repo.settings()));
    let (sender, found) = std::sync::mpsc::channel();
    let _look = Look::start(repo.path(), Arc::new(move || git.clone()), move |found| {
        let _ = sender.send(found);
    });
    let Some((repository, _)) = found.recv()? else {
        println!("git found no repository");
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
    let start = Instant::now();
    let diff = read(repository, DiffOf::Current)?;
    println!("read after {:.0?}", start.elapsed());
    let window = cx.open_window(size(px(1400.0), px(1000.0)), |_, cx| {
        cx.new(|cx| {
            let mut view = DiffView::new(Arrangement::Below, cx);
            view.show(diff, cx);
            view
        })
    })?;
    // Git runs on a real thread.
    cx.allow_parking();
    while !window.read_with(&cx, |view, _| view.is_settled())? {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("on screen after {:.0?}", start.elapsed());

    println!("half of the frames, 99 of 100, and the slowest:");
    for (columns, layout) in [(Columns::One, "one column"), (Columns::Two, "side by side")] {
        cx.update(|cx| change_settings::<Looks>(cx, |looks| looks.columns = columns));
        window.update(&mut cx, |view, _, cx| view.follow_looks(cx))?;
        for (by, name) in [
            (0.0, "standing still"),
            (12.0, "slowly"),
            (900.0, "by pages"),
            (-2_500.0, "back, in leaps"),
        ] {
            let times = measure(&mut cx, window, by)?;
            let at = |share: usize| times[(times.len() - 1) * share / 100];
            let (half, most, all) = (at(50), at(99), at(100));
            println!("{layout}, {name}: {half:.2?} {most:.2?} {all:.2?}");
        }
    }
    Ok(())
}

/// The times of many frames, sorted. What comes from other threads in between, such as
/// colours, is taken in outside of them, and drawn within.
fn measure(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<DiffView>,
    by: f32,
) -> Result<Vec<Duration>> {
    let mut times = Vec::new();
    for _ in 0..FRAMES {
        window.update(cx, |_, _, cx| cx.notify())?;
        let time = cx.update_window(window.into(), |_, window, cx| {
            let start = Instant::now();
            let turned = ScrollEvent {
                position: point(px(700.0), px(500.0)),
                delta: ScrollDelta::Pixels(point(px(0.0), px(-by))),
                ..ScrollEvent::default()
            };
            window.dispatch_event(PlatformInput::Scroll(turned), cx);
            window.draw(cx).clear(cx);
            start.elapsed()
        })?;
        times.push(time);
        cx.run_until_parked();
    }
    times.sort_unstable();
    Ok(times)
}

fn read(repository: Repository, of: DiffOf) -> Result<Diff> {
    let (sender, answer) = std::sync::mpsc::channel();
    let _comparison = Comparison::start(repository, of, move |compared| {
        let _ = sender.send(compared);
    });
    Ok(answer.recv()??.map_or_default(|compared| compared.diff))
}
