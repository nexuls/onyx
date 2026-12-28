//! Pictures of the built-in themes that are not Strata.

use onyx_theme::BuiltIn;

use super::*;

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_github_themes() {
    let tree = Tree::new(FILES);
    for (name, appearance) in [
        ("github-dark", Appearance::Dark),
        ("github-light", Appearance::Light),
    ] {
        let palette = BuiltIn::GitHub.palette(appearance);
        let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
            onyx_ui::set_look(Look::from(palette.clone()), cx);
            three_panes(shell, window, cx);
        };
        save(name, appearance, &tree.path(), prepare);
    }
}
