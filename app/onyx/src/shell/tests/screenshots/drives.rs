//! Pictures of the drives in the sidebar, and of the question for a passphrase.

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
    for (name, look, typed) in [
        (
            "unlock-dark",
            Appearance::Dark,
            &["g", "u", "e", "s", "s", "enter"][..],
        ),
        ("unlock-light", Appearance::Light, &[]),
    ] {
        let ask = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
            shell.unlock(dormant("Private", Lock::Locked), window, cx);
        };
        let act = |window: &mut Window, cx: &mut App| {
            bind_keys(cx);
            window.draw(cx).clear(cx);
            for key in typed {
                window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            }
            // Another thread refuses it.
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        save_after(name, look, &tree.path(), ask, act);
    }
}
