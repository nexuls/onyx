//! Onyx: starts the app and opens its window.
//!
//! This crate is the composition root. It creates windows and connects slices to
//! each other. Rules about files belong in the slices, not here.

mod shell;

use gpui_kit::component::TitleBar;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, Result, Task, WindowBounds, WindowOptions, px,
    size,
};

use onyx_appearance_ui::AppearanceModel;
use shell::Shell;

// The driver lets any program of the same user control the app, so a build meant
// for people must never contain it.
#[cfg(all(feature = "driver", not(debug_assertions)))]
compile_error!("the `driver` feature is only for debug builds");

fn main() {
    // `ONYX_LOG=debug` shows more. Warnings are always worth seeing.
    env_logger::init_from_env(env_logger::Env::new().filter_or("ONYX_LOG", "warn"));

    gpui_kit::application()
        .with_assets(onyx_ui::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            onyx_appearance_ui::init(cx);

            // One window for now, so closing it ends the app.
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let service = onyx_platform::themes::service().into();
            let folder = onyx_platform::settings_folder();
            let appearance = AppearanceModel::start(service, folder, cx);
            cx.spawn(async move |cx| {
                let appearance = appearance.await;
                let window = cx.update(|cx| open_window(appearance, cx));
                // Without a window the app would keep running with nothing to show.
                if let Err(error) = window.await {
                    log::error!("could not open a window: {error:#}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
}

fn open_window(
    appearance: Entity<AppearanceModel>,
    cx: &mut App,
) -> Task<Result<(AnyWindowHandle, Entity<Shell>)>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(
            None,
            size(px(1200.0), px(760.0)),
            cx,
        )),
        window_min_size: Some(size(px(480.0), px(320.0))),
        app_id: Some("onyx".into()),
        ..TitleBar::window_options()
    };
    gpui_kit::open_window(options, cx, |window, cx| {
        appearance.update(cx, |model, cx| model.follow(window, cx));
        cx.new(|cx| Shell::new(appearance, cx))
    })
}
