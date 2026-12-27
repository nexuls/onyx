//! Draws a view to an image without opening a window.
//!
//! This is how UI work is looked at on Linux, where a screenshot of a live
//! window is not available (see `.agents/guides/testing.md`). It needs a
//! working graphics driver.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::tokens::text;
use anyhow::{Result, ensure};
use gpui_kit::{App, AppContext as _, Context, HeadlessAppContext, Pixels, Render, Size, Window};
use onyx_theme::Look;

/// Views that wait for a disk or a thread are given this long.
const PATIENCE: Duration = Duration::from_secs(10);

/// Between two looks at a view that is not ready yet.
const PAUSE: Duration = Duration::from_millis(5);

/// Builds a view, draws it once in the given look and saves a PNG.
///
/// # Errors
///
/// Fails when there is no graphics driver, or the file cannot be written.
pub fn save_screenshot<V: Render + 'static>(
    file: &Path,
    size: Size<Pixels>,
    look: Look,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
) -> Result<()> {
    save_screenshot_when(file, size, look, build, |_, _| true)
}

/// Like [`save_screenshot`], for views that need a moment until they are ready.
///
/// # Errors
///
/// Fails also when the view does not get ready.
pub fn save_screenshot_when<V: Render + 'static>(
    file: &Path,
    size: Size<Pixels>,
    look: Look,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ready: impl Fn(&V, &App) -> bool,
) -> Result<()> {
    save_screenshot_after(file, size, look, build, ready, |_, _| {})
}

/// Like [`save_screenshot_when`], but does something with the finished window
/// first, such as holding a tab over an edge.
///
/// # Errors
///
/// Fails also when the view does not get ready.
pub fn save_screenshot_after<V: Render + 'static>(
    file: &Path,
    size: Size<Pixels>,
    look: Look,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ready: impl Fn(&V, &App) -> bool,
    act: impl FnOnce(&mut Window, &mut App),
) -> Result<()> {
    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(crate::Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx: &mut App| {
        gpui_kit::init(cx);
        crate::init(cx);
        crate::set_look(look, cx);
        // A picture should show the end of a transition, not its start.
        cx.set_reduce_motion(true);
    });
    let window = cx.open_window(size, |window, cx| {
        // The root of a real window does this.
        window.set_rem_size(text::BASE);
        cx.new(|cx| build(window, cx))
    })?;
    // Threads may wake the view.
    cx.allow_parking();
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        if window.read_with(&cx, |view, cx| ready(view, cx))? {
            break;
        }
        ensure!(start.elapsed() < PATIENCE, "the view did not get ready");
        // Timers go by a clock of the test, which would stand still.
        std::thread::sleep(PAUSE);
        cx.advance_clock(PAUSE);
    }
    cx.update_window(window.into(), |_, window, cx| {
        window.draw(cx).clear(cx);
        act(window, cx);
    })?;
    cx.run_until_parked();
    cx.capture_screenshot(window.into())?.save(file)?;
    Ok(())
}
