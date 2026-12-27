//! Covers.

use super::*;

#[gpui_kit::test]
async fn a_song_shows_its_cover(cx: &mut TestAppContext) {
    let mut song = open("seconds 9\nsound\ncover", Start::WhenAsked, cx).await;
    song.wait(|view| view.cover().is_some());
    let mut plain = open("seconds 9\nsound", Start::WhenAsked, cx).await;
    plain.draw();
    assert!(
        plain
            .view
            .read_with(&plain.hand, |view, _| view.cover().is_none())
    );
}
