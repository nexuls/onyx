//! Draws a view to an image without opening a window.
//!
//! This is how UI work is looked at on Linux, where a screenshot of a live
//! window is not available (see `.agents/guides/testing.md`). It needs a
//! working graphics driver.

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use gpui_kit::{App, AppContext as _, Context, HeadlessAppContext, Pixels, Render, Size, Window};
use onyx_theme::Look;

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
    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(crate::Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx: &mut App| {
        gpui_kit::init(cx);
        crate::init(cx);
        crate::set_look(look, cx);
    });
    let window = cx.open_window(size, |window, cx| cx.new(|cx| build(window, cx)))?;
    cx.run_until_parked();
    cx.capture_screenshot(window.into())?.save(file)?;
    Ok(())
}
