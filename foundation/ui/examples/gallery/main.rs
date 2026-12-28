//! Every token and shared component on one page.
//!
//! ```sh
//! cargo run -p onyx-ui --example gallery --features test-support
//! cargo run -p onyx-ui --example gallery --features test-support -- --save .screenshots
//! ```
//!
//! The first opens a window. The second draws both themes to PNG files without
//! one, which is how to review a visual change.

mod controls;
mod page;

use std::path::Path;

use gpui_kit::{AppContext as _, TaskExt as _, WindowBounds, WindowOptions, px, size};
use onyx_theme::Look;
use onyx_ui::testing::save_screenshot;
use onyx_ui::tokens::Appearance;

use page::Gallery;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => open_window(),
        ["--save", folder] => save(Path::new(folder)),
        _ => eprintln!("usage: gallery [--save <existing folder>]"),
    }
}

fn save(folder: &Path) {
    for (appearance, name) in [
        (Appearance::Dark, "gallery-dark.png"),
        (Appearance::Light, "gallery-light.png"),
    ] {
        let file = folder.join(name);
        let result = save_screenshot(
            &file,
            size(px(1080.0), px(960.0)),
            Look::strata(appearance),
            |_, _| Gallery,
        );
        match result {
            Ok(()) => println!("saved {}", file.display()),
            Err(error) => eprintln!("could not save {}: {error:#}", file.display()),
        }
    }
}

fn open_window() {
    gpui_kit::application()
        .with_assets(onyx_ui::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(
                    None,
                    size(px(1080.0), px(960.0)),
                    cx,
                )),
                ..WindowOptions::default()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                let system = onyx_ui::appearance_of(window.appearance());
                onyx_ui::set_look(Look::strata(system), cx);
                cx.new(|_| Gallery)
            })
            .detach_and_log_err(cx);
        });
}
