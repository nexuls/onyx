//! Tests of the command that opens a terminal.

use onyx_platform::TerminalError;

use super::transfers::press;
use super::*;

/// Opens nothing, but leaves a mark in the folder. A folder with the name
/// `locked` does not work.
pub(super) fn pretend(folder: &AbsPath) -> Result<(), TerminalError> {
    if folder.as_path().ends_with("locked") {
        return Err(TerminalError::None);
    }
    let mark = folder.join(&EntryName::parse("terminal").unwrap());
    onyx_fs::create_folder(&mark).unwrap();
    Ok(())
}

#[gpui_kit::test]
async fn a_terminal_opens_in_the_folder_in_question(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "locked/", "x = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "3 items", cx);
    let marks = |cx: &mut TestAppContext| {
        cx.run_until_parked();
        [tree.at("docs/terminal"), tree.at("terminal")].map(|mark| mark.exists())
    };
    press(window, "down shift-f4", cx);
    assert_eq!(marks(cx), [true, false]);
    // One that is chosen, but does not work.
    press(window, "down shift-f4", cx);
    cx.run_until_parked();
    let title = "The terminal could not be opened";
    cx.update_window(window, |_, window, cx| {
        window.draw(cx).clear(cx);
        assert!(window.try_find_by_label(title).is_some());
    })
    .unwrap();
    // A file is no folder to open one in.
    press(window, "end shift-f4", cx);
    assert_eq!(marks(cx), [true, true]);
}
