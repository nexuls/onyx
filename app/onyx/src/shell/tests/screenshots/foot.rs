//! Pictures of the line at the bottom of the sidebar while a song plays. Those of files that
//! are copied show the same line at work.

use super::super::films::FILES;
use super::*;

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_what_plays() {
    onyx_player::testing::make_up();
    let tree = Tree::new(FILES);
    tree.write("Morning in the quarry.mp3", "seconds 50\nsound");
    let song = tree
        .path()
        .join(&EntryName::parse("Morning in the quarry.mp3").unwrap());
    for (name, look) in [
        ("foot-song-dark", Appearance::Dark),
        ("foot-song-light", Appearance::Light),
    ] {
        let song = song.clone();
        let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
            shell.with_files(window, cx, |files, window, cx| {
                files.open_file(song, window, cx);
            });
        };
        let ready = |shell: &Shell, cx: &App| {
            // The player says so to the line only once it was drawn.
            let film = shell.files.read(cx).current(cx).read(cx).player().cloned();
            film.is_some_and(|film| film.read(cx).is_settled() && film.read(cx).is_playing())
        };
        let usual = size(px(1200.0), px(720.0));
        save_when(name, usual, look, &tree.path(), prepare, ready, |_, _| {});
    }
}
