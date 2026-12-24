//! Tests of the frame, and the pictures of it that people look at.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{App, TestAppContext, WindowOptions, px, size};
use onyx_appearance::{NoThemes, ThemeService};
use onyx_appearance_ui::Loaded;
use onyx_theme::{Appearance, Look};
use onyx_ui::testing::save_screenshot;

use super::*;

/// The model without a settings file, so that nothing of the user is touched.
fn model(service: Arc<dyn ThemeService>, cx: &mut App) -> Entity<AppearanceModel> {
    let loaded = Loaded::read(service, None, Appearance::Dark);
    cx.new(|cx| AppearanceModel::new(loaded, cx))
}

#[gpui_kit::test]
async fn every_area_is_named_for_screen_readers(cx: &mut TestAppContext) {
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        let model = model(Arc::new(NoThemes), cx);
        gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            cx.new(|cx| Shell::new(model, cx))
        })
    });
    let (window, _) = opening.await.unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, window, _| {
        for label in ["Sidebar", "Files", "Status"] {
            assert!(window.try_find_by_label(label).is_some(), "{label}");
        }
    })
    .unwrap();
}

/// Saves pictures to look at; see `.agents/guides/testing.md`.
#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.screenshots");
    let file = |name: &str| PathBuf::from(folder).join(format!("{name}.png"));
    for (appearance, name) in [
        (Appearance::Dark, "shell-dark"),
        (Appearance::Light, "shell-light"),
    ] {
        let look = Look::strata(appearance);
        save_screenshot(
            &file(name),
            size(px(1000.0), px(640.0)),
            look.clone(),
            |_, cx| {
                let model = model(Arc::new(NoThemes), cx);
                onyx_ui::set_look(look, cx);
                Shell::new(model, cx)
            },
        )
        .unwrap();
    }
    // With what is installed on this computer.
    save_screenshot(
        &file("appearance"),
        size(px(1000.0), px(900.0)),
        Look::strata(Appearance::Dark),
        |window, cx| {
            let model = model(onyx_platform::themes::service().into(), cx);
            let mut shell = Shell::new(model, cx);
            shell.toggle_appearance(window, cx);
            shell
        },
    )
    .unwrap();
}
