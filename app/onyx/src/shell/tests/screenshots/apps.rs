//! Pictures of the choice of an app.

use onyx_apps_ui::Purpose;
use onyx_core::NonEmpty;

use super::super::apps::are_listed;
use super::*;
use crate::shell::properties::Back;

fn save_apps(
    name: &str,
    size: Size<Pixels>,
    look: Appearance,
    tree: &Tree,
    typed: &[&'static str],
) {
    let service = onyx_apps::service();
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        shell.apps = OwnApp::new(service, onyx_apps::Elsewhere::default());
        let file = AbsPath::parse(tree.at("notes.md")).unwrap();
        shell.show_apps(
            NonEmpty::one(file),
            Purpose::Open,
            Back::ToTheFiles,
            window,
            cx,
        );
    };
    let act = |window: &mut Window, cx: &mut App| {
        bind_keys(cx);
        for key in typed {
            window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            window.draw(cx).clear(cx);
        }
    };
    save_when(name, size, look, &tree.path(), prepare, are_listed, act);
}

#[test]
#[ignore = "needs a GPU, writes pictures, and shows the apps of this computer"]
fn save_screenshots_of_the_apps() {
    let tree = Tree::new(FILES);
    let usual = size(px(1000.0), px(680.0));
    save_apps("apps-light", usual, Appearance::Light, &tree, &["down"]);
    save_apps("apps-dark", usual, Appearance::Dark, &tree, &["down"]);
    save_apps("apps-found", usual, Appearance::Dark, &tree, &["o", "f"]);
    let narrow = size(px(480.0), px(420.0));
    save_apps(
        "apps-nothing",
        narrow,
        Appearance::Light,
        &tree,
        &["q", "q"],
    );
}
