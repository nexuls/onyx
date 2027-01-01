//! Tests of what Onyx is for the desktop.

use super::*;
use crate::settings::Page;

#[gpui_kit::test]
async fn onyx_becomes_the_file_manager(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_settings(Some(Page::Apps), window, cx);
        });
    })
    .unwrap();
    let service = tree.at(".data/dbus-1/services/org.freedesktop.FileManager1.service");
    let wait_for = |there: bool, cx: &mut TestAppContext| {
        let start = Instant::now();
        while !shows(window, "Open folders in Onyx", cx) || service.exists() != there {
            assert!(start.elapsed() < Duration::from_secs(10), "{there}");
            std::thread::sleep(Duration::from_millis(2));
        }
        // What the page says is read after that.
        cx.run_until_parked();
    };
    wait_for(false, cx);
    click(window, "Open folders in Onyx", cx);
    wait_for(true, cx);
    let list = std::fs::read_to_string(tree.at(".desktop/mimeapps.list")).unwrap();
    assert!(list.contains("inode/directory=onyx-open.desktop"), "{list}");
}
