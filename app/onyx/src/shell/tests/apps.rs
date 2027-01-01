//! Tests of opening files with another app.

use onyx_apps::{App as Installed, AppError, AppService, Desktop, Offer};
use onyx_core::NonEmpty;

use super::super::dialog::Content;
use super::transfers::press;
use super::*;

/// Starts nothing, but leaves a folder with the name of the app beside the file.
/// One app is always gone.
pub(super) struct Pretended(pub(super) AbsPath);

impl AppService for Pretended {
    fn offer(&self, _: &NonEmpty<AbsPath>) -> Result<Offer, AppError> {
        let app = |title: &str| Installed {
            id: title.into(),
            title: title.into(),
            icon: None,
        };
        Ok(Offer {
            kind: None,
            usual: Some(app("Text Editor")),
            fitting: vec![app("Notes"), app("Writer")],
            others: ["Image Viewer", "Music Player", "Web Browser"]
                .map(app)
                .into(),
        })
    }

    fn open(&self, app: &Installed, files: &NonEmpty<AbsPath>) -> Result<(), AppError> {
        if app.title == "Writer" {
            return Err(AppError::Gone);
        }
        let name = format!("{} {}", app.title, files.count());
        let folder = files.first().parent().unwrap();
        onyx_fs::create_folder(&folder.join(&EntryName::parse(name).unwrap())).unwrap();
        Ok(())
    }

    fn choices(&self) -> Result<AbsPath, AppError> {
        Err(AppError::NotOffered)
    }

    /// Everything of it is in the folder of the test.
    fn desktop(&self) -> Option<Desktop> {
        let below = |name: &str| self.0.join(&EntryName::parse(name).unwrap());
        let (program, data, config) = (below("onyx"), below(".data"), below(".desktop"));
        Desktop::new(&program, data, config, "", Vec::new())
    }
}

/// Waits until the apps are listed.
pub(super) fn are_listed(shell: &Shell, cx: &App) -> bool {
    match shell.content() {
        Some(Content::Apps(view)) => view.read(cx).is_ready(),
        Some(
            Content::Settings(_)
            | Content::Trash(_)
            | Content::QuickPreview(..)
            | Content::Closing(_)
            | Content::Trust(_)
            | Content::Doubt(_)
            | Content::Unlock(_)
            | Content::Archive(_)
            | Content::Compress(_)
            | Content::Properties(_),
        )
        | None => false,
    }
}

#[track_caller]
fn wait_for_apps(shell: &Entity<Shell>, cx: &mut TestAppContext) {
    wait("the apps", cx, |cx| {
        cx.update(|cx| are_listed(shell.read(cx), cx))
    });
}

/// Apps are found and started elsewhere, which takes a moment.
#[track_caller]
fn wait(what: &str, cx: &mut TestAppContext, done: impl Fn(&mut TestAppContext) -> bool) {
    let start = Instant::now();
    while !done(cx) {
        cx.run_until_parked();
        assert!(start.elapsed() < Duration::from_secs(10), "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[gpui_kit::test]
async fn files_open_with_the_chosen_app(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 2"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    // Nothing is chosen, so there is nothing to ask about.
    press(window, "shift-enter", cx);
    assert!(cx.update(|cx| shell.read(cx).content().is_none()));
    press(window, main_key!("a"), cx);
    press(window, "shift-enter", cx);
    wait_for_apps(&shell, cx);
    // Onyx itself is on top, and then the usual app of the system.
    press(window, "down down enter", cx);
    wait("the app", cx, |_| tree.at("Notes 2").exists());
    // The files have the keys again.
    assert!(cx.update(|cx| shell.read(cx).content().is_none()));
    wait_for_status(&shell, "2 items selected, 2 bytes", cx);

    // The last one, since the folder that was just made may be on top by now.
    press(window, "end shift-enter", cx);
    wait_for_apps(&shell, cx);
    press(window, "down down down enter", cx);
    let title = "Writer could not be opened";
    wait(title, cx, |cx| {
        cx.update_window(window, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.try_find_by_label(title).is_some()
        })
        .unwrap()
    });
}

#[gpui_kit::test]
async fn onyx_can_be_picked_like_any_other_app(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = 1", "b.gif = GIF89a"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    press(window, main_key!("a"), cx);
    press(window, "shift-enter", cx);
    wait_for_apps(&shell, cx);
    press(window, "enter", cx);
    let start = Instant::now();
    while tabs(&shell, cx).0.len() < 3 {
        assert!(start.elapsed() < Duration::from_secs(10), "no tabs");
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(tabs(&shell, cx).0[1..], ["a.txt", "b.gif"]);
}
