//! Shows what changed in a repository, or in one of its commits:
//!
//! ```sh
//! cargo run -p onyx-git-ui --example diff -- <folder> [<commit>]
//! cargo run -p onyx-git-ui --example diff -- --save <existing folder> <folder> [<commit>]
//! ```
//!
//! The second one saves pictures, dark and light, in one column and in two.

use std::path::Path;
use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Window, WindowBounds, WindowOptions, div, px, size};
use onyx_core::AbsPath;
use onyx_git::{Columns, CommitId, Comparison, Diff, DiffOf, Git, Look, Looks, Repository};
use onyx_git_ui::{Arrangement, DiffView};
use onyx_theme::Look as Theme;
use onyx_ui::components::Segments;
use onyx_ui::testing::save_screenshot_when;
use onyx_ui::tokens::{Appearance, space};
use onyx_ui::{ActiveSettings as _, ActiveStrata as _, ToHsla as _, change_settings};

type Failure = Box<dyn std::error::Error>;

/// The diff below a choice of its layout.
struct Example(Entity<DiffView>);

impl Example {
    fn new(diff: Diff, columns: Columns, cx: &mut Context<Self>) -> Self {
        change_settings::<Looks>(cx, |looks| looks.columns = columns);
        Self(cx.new(|cx| {
            let mut view = DiffView::new(Arrangement::Below, cx);
            view.show(diff, cx);
            view
        }))
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let view = self.0.clone();
        let options = [(Columns::One, "One column"), (Columns::Two, "Side by side")];
        let chosen = cx.settings::<Looks>().columns;
        let choose = move |columns, _: &mut Window, cx: &mut App| {
            change_settings::<Looks>(cx, |looks| looks.columns = columns);
            view.update(cx, DiffView::follow_looks);
        };
        let bar = div().p(space::SMALL).flex().justify_end();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(palette.sheet.hsla())
            .text_color(palette.text.hsla())
            .child(bar.child(Segments::new("Layout", chosen, options, choose)))
            .child(div().flex_1().min_h_0().child(self.0.clone()))
    }
}

fn main() -> Result<(), Failure> {
    let mut arguments: Vec<_> = std::env::args().skip(1).collect();
    let pictures = (arguments.first().is_some_and(|first| first == "--save")
        && arguments.len() > 1)
        .then(|| arguments.drain(..2).next_back())
        .flatten();
    let (repository, of) = match &arguments[..] {
        [folder] => (find(folder)?, DiffOf::Current),
        [folder, id] => (find(folder)?, DiffOf::Commit(CommitId::parse(id)?)),
        _ => return Err("which folder?".into()),
    };
    let diff = read(repository, of)?;
    match pictures {
        Some(folder) => save(Path::new(&folder), &diff)?,
        None => open(diff),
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

fn save(folder: &Path, diff: &Diff) -> Result<(), Failure> {
    for (appearance, look) in [(Appearance::Dark, "dark"), (Appearance::Light, "light")] {
        for (columns, layout) in [(Columns::One, "one"), (Columns::Two, "two")] {
            let file = folder.join(format!("diff-{layout}-{look}.png"));
            save_screenshot_when(
                &file,
                size(px(1080.0), px(960.0)),
                Theme::strata(appearance),
                |_, cx| Example::new(diff.clone(), columns, cx),
                |example, cx| example.0.read(cx).is_settled() && example.0.read(cx).is_colored(),
            )?;
            println!("saved {}", file.display());
        }
    }
    Ok(())
}

fn open(diff: Diff) {
    let app = gpui_kit::application().with_assets(onyx_ui::Assets);
    app.run(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        onyx_git_ui::init(cx);
        let bounds = WindowBounds::centered(None, size(px(1080.0), px(960.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            let system = onyx_ui::appearance_of(window.appearance());
            onyx_ui::set_look(Theme::strata(system), cx);
            cx.new(|cx| Example::new(diff, Columns::One, cx))
        })
        .detach_and_log_err(cx);
    });
}

fn read(repository: Repository, of: DiffOf) -> Result<Diff, Failure> {
    let (sender, answer) = std::sync::mpsc::channel();
    let _comparison = Comparison::start(repository, of, move |compared| {
        let _ = sender.send(compared);
    });
    Ok(answer.recv()??.ok_or("there is no such commit")?.diff)
}
