//! Shows the history of a repository, or of a file or folder in it:
//!
//! ```sh
//! cargo run -p onyx-git-ui --example history -- <folder> [<file, or folder with a slash>]
//! cargo run -p onyx-git-ui --example history -- --save <existing folder> <folder> [<file>]
//! ```
//!
//! The second one saves pictures, dark and light, wide and narrow.

use std::path::Path;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{Focusable as _, WindowBounds, WindowOptions, px, size};
use onyx_core::AbsPath;
use onyx_git::{Git, HistoryOf, Look, RepoPath, Repository};
use onyx_git_ui::HistoryView;
use onyx_theme::Look as Theme;
use onyx_ui::testing::save_screenshot_after;
use onyx_ui::tokens::Appearance;

type Failure = Box<dyn std::error::Error>;

fn main() -> Result<(), Failure> {
    let mut arguments: Vec<_> = std::env::args().skip(1).collect();
    let pictures = (arguments.first().is_some_and(|first| first == "--save")
        && arguments.len() > 1)
        .then(|| arguments.drain(..2).next_back())
        .flatten();
    let (repository, of) = match &arguments[..] {
        [folder] => (find(folder)?, HistoryOf::AllBranches),
        [folder, path] => {
            let of = match path.strip_suffix('/') {
                Some(path) => HistoryOf::Folder(RepoPath::parse(path)?),
                None => HistoryOf::File(RepoPath::parse(path)?),
            };
            (find(folder)?, of)
        }
        _ => return Err("which folder?".into()),
    };
    match pictures {
        Some(folder) => save(Path::new(&folder), &repository, &of)?,
        None => open(repository, of),
    }
    Ok(())
}

fn find(folder: &str) -> Result<Repository, Failure> {
    let folder = AbsPath::parse(std::path::absolute(folder)?)?;
    let (sender, found) = std::sync::mpsc::channel();
    let _look = Look::start(folder, Arc::new(Git::find), move |found| {
        let _ = sender.send(found);
    });
    let (repository, _) = found.recv()?.ok_or("there is no repository")?;
    Ok(repository)
}

fn save(folder: &Path, repository: &Repository, of: &HistoryOf) -> Result<(), Failure> {
    for (appearance, look) in [(Appearance::Dark, "dark"), (Appearance::Light, "light")] {
        for (width, layout) in [(1080.0, "wide"), (300.0, "narrow")] {
            let file = folder.join(format!("history-{layout}-{look}.png"));
            save_screenshot_after(
                &file,
                size(px(width), px(720.0)),
                Theme::strata(appearance),
                |window, cx| {
                    onyx_git_ui::init(cx);
                    let mut view = HistoryView::new(window, cx);
                    view.open(repository.clone(), of.clone(), cx);
                    view.focus_handle(cx).focus(window, cx);
                    view
                },
                |view, _| view.is_settled(),
                |window, cx| {
                    for key in ["down", "down", "down"] {
                        if let Ok(key) = gpui_kit::Keystroke::parse(key) {
                            window.dispatch_keystroke(key, cx);
                        }
                    }
                },
            )?;
            println!("saved {}", file.display());
        }
    }
    Ok(())
}

fn open(repository: Repository, of: HistoryOf) {
    let app = gpui_kit::application().with_assets(onyx_ui::Assets);
    app.run(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        onyx_git_ui::init(cx);
        let bounds = WindowBounds::centered(None, size(px(1080.0), px(720.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            let system = onyx_ui::appearance_of(window.appearance());
            onyx_ui::set_look(Theme::strata(system), cx);
            cx.new(|cx| {
                let mut view = HistoryView::new(window, cx);
                view.open(repository, of, cx);
                view.focus_handle(cx).focus(window, cx);
                view
            })
        })
        .detach_and_log_err(cx);
    });
}
