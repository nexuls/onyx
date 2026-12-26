//! Pictures of the drives in the sidebar.

use gpui_kit::MouseMoveEvent;

use super::*;

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_drives() {
    let tree = Tree::new(FILES);
    for (name, look) in [
        ("drives-dark", Appearance::Dark),
        ("drives-light", Appearance::Light),
    ] {
        // The pointer is on a drive that can go.
        let hover = |window: &mut Window, cx: &mut App| {
            window.draw(cx).clear(cx);
            let position = window.find_by_label("Camera").bounds().center();
            let moved = MouseMoveEvent {
                position,
                ..MouseMoveEvent::default()
            };
            window.dispatch_event(gpui_kit::PlatformInput::MouseMove(moved), cx);
        };
        save_after(name, look, &tree.path(), |_, _, _| {}, hover);
    }
}
