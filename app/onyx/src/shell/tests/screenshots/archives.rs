//! Pictures of the questions about archives.

use std::ops::ControlFlow;

use super::super::super::dialog::Content;
use super::*;

/// A job that waits for the answer. It ends with the window.
fn save_question(name: &str, look: Appearance, ask: fn(&onyx_archive_ui::Asker, &AbsPath)) {
    let tree = Tree::new(FILES);
    let archive = AbsPath::parse(tree.at("Archive.zip")).unwrap();
    save_when(
        name,
        size(px(1200.0), px(720.0)),
        look,
        &tree.path(),
        move |shell, _, _| {
            let asker = shell.archives.asker.clone();
            std::thread::spawn(move || ask(&asker, &archive));
        },
        |shell, _| matches!(shell.content(), Some(Content::Archive(_))),
        |_, _| {},
    );
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_archives() {
    let (dark, light) = (Appearance::Dark, Appearance::Light);
    save_question("archive-password", dark, |asker, archive| {
        asker.password(archive, false, &|| ControlFlow::Continue(()));
    });
    save_question("archive-password-wrong", light, |asker, archive| {
        asker.password(archive, true, &|| ControlFlow::Continue(()));
    });
    save_question("archive-bomb", light, |asker, archive| {
        let size = ByteSize::new(10_400_000_000);
        asker.accepts(archive, size, &|| ControlFlow::Continue(()));
    });
}
