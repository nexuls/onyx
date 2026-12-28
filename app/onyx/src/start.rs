//! What the window shows first, and how large it is.
//!
//! Usually everything is as it was left. A folder named on the command line, as
//! other apps do it to show a folder, gets a window with nothing else in it.

use std::env;

use gpui_kit::{App, Bounds, Pixels, Size, Window, WindowBounds, px, size};
use onyx_core::AbsPath;
use onyx_settings::General;
use onyx_workbench::{TabContent, WindowSize, Workspace};

use crate::memory::Memory;

/// What Onyx was started for.
pub(crate) enum Start {
    /// To show this folder.
    Named(AbsPath),
    /// To go on. The folder is for the first start of all.
    Usual(AbsPath),
}

impl Start {
    /// Reads the command line. `None` means the system knows no folder at all.
    pub(crate) fn read() -> Option<Self> {
        let usual = || onyx_platform::home_folder().or_else(current);
        named()
            .map(Self::Named)
            .or_else(|| usual().map(Self::Usual))
    }

    /// The tabs to begin with.
    pub(crate) fn tabs(self, memory: &mut Memory, general: &General) -> Workspace<TabContent> {
        match self {
            Self::Named(folder) => {
                memory.keep_session();
                Workspace::new(TabContent::Folder(folder))
            }
            Self::Usual(home) => {
                if let Some(folder) = general.start_in(&home) {
                    memory.start_anew();
                    return Workspace::new(TabContent::Folder(folder.clone()));
                }
                let left = memory.session().tabs.clone();
                left.unwrap_or_else(|| Workspace::new(TabContent::Folder(home)))
            }
        }
    }
}

fn named() -> Option<AbsPath> {
    let argument = env::args_os().nth(1)?;
    // Joining an absolute path gives that path.
    let path = env::current_dir().unwrap_or_default().join(argument);
    AbsPath::parse(path)
        .inspect_err(|error| log::warn!("cannot open the given folder: {error}"))
        .ok()
}

fn current() -> Option<AbsPath> {
    AbsPath::parse(env::current_dir().ok()?).ok()
}

/// The size of a window, to remember.
pub(crate) fn size_of(window: &Window) -> WindowSize {
    let bounds = window.window_bounds();
    let Size { width, height } = bounds.get_bounds().size;
    let maximized = matches!(bounds, WindowBounds::Maximized(_));
    WindowSize::new(width.into(), height.into(), maximized)
}

/// As large as it was, in the middle of the screen, and never larger than that.
/// The last one may have been on a larger screen.
pub(crate) fn bounds(last: Option<WindowSize>, cx: &App) -> WindowBounds {
    let (width, height) = last.map_or((1200.0, 760.0), WindowSize::size);
    let mut wanted: Size<Pixels> = size(px(width), px(height));
    if let Some(screen) = cx.primary_display() {
        wanted = wanted.min(&screen.bounds().size);
    }
    let bounds = Bounds::centered(None, wanted, cx);
    if last.is_some_and(|last| last.maximized) {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}
