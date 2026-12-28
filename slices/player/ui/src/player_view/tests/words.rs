//! Subtitles, small pictures and covers.

use super::*;
use crate::actions::ChooseSubtitles;
use crate::habits;

const SPOKEN: &str = "seconds 20\npicture 64 36\nsound\nsubtitles eng\nsubtitles ger";

fn shown(film: &Cinema) -> Vec<String> {
    film.view.read_with(&film.hand, |view, _| {
        let words = |cue: &onyx_player::Cue| cue.runs.iter().map(|it| it.text.as_str()).collect();
        view.cues().map(words).collect()
    })
}

#[gpui_kit::test]
async fn subtitles_come_when_asked_and_stay_for_the_next_film(cx: &mut TestAppContext) {
    let mut film = open(SPOKEN, Start::WhenAsked, cx).await;
    film.press("1");
    assert_eq!(shown(&film), [""; 0]);
    film.press("c");
    film.wait(|view| view.cues().count() == 1);
    assert_eq!(shown(&film), ["Where is she?"]);
    film.bounds_of("Where is she?");
    film.press("c");
    assert_eq!(shown(&film), [""; 0]);

    film.hand.dispatch_action(ChooseSubtitles(Some(1)));
    film.wait(|view| view.cues().count() == 1);
    let next = open(SPOKEN, Start::WhenAsked, cx).await;
    let mut next = next;
    next.wait(|view| view.words.chosen == Some(onyx_player::Source::Inside(1)));
    next.hand.dispatch_action(ChooseSubtitles(None));
    assert!(!cx.update(|cx| habits::now(cx).has_words));
}

#[gpui_kit::test]
async fn keys_change_how_subtitles_look(cx: &mut TestAppContext) {
    let mut film = open(SPOKEN, Start::WhenAsked, cx).await;
    let before = cx.update(|cx| habits::now(cx));
    film.press("+ + - o w w");
    let after = cx.update(|cx| habits::now(cx));
    assert!(after.words_size > before.words_size);
    assert_eq!((after.letters.get(), after.ground.get()), (25, 0));
    film.press("- = o o o w w w");
    let last = cx.update(|cx| habits::now(cx));
    assert_eq!((last.letters, last.ground), (before.letters, before.ground));
    assert_eq!(last.words_size, after.words_size);
}

#[gpui_kit::test]
async fn files_beside_a_film_are_found(cx: &mut TestAppContext) {
    let mut film = open("seconds 20\npicture 64 36", Start::WhenAsked, cx).await;
    film.press("c");
    assert!(
        film.view
            .read_with(&film.hand, |view, _| view.words.chosen.is_none())
    );
    let words = "1\n00:00:00,000 --> 00:00:09,000\nVon hier\n";
    film.tree.write("film.de.srt", words);
    let view = film.view.clone();
    view.update(&mut film.hand, |view, cx| view.look_for_words(cx));
    film.wait(|view| view.choices().len() == 1);
    let name = film
        .view
        .read_with(&film.hand, |view, _| view.choices()[0].name.clone());
    assert_eq!(name, "German (own file)");
    film.press("c");
    film.wait(|view| view.cues().count() == 1);
    assert_eq!(shown(&film), ["Von hier"]);
    film.press("c");
}

#[gpui_kit::test]
async fn the_bar_shows_small_pictures(cx: &mut TestAppContext) {
    let mut film = open(FILM, Start::WhenAsked, cx).await;
    let bar = film.bounds_of("Place in the film");
    let count = |film: &Cinema| {
        film.view
            .read_with(&film.hand, |view, _| view.small.count())
    };
    assert_eq!(count(&film), 0);
    for x in [0.2, 0.2001, 0.8] {
        let at = point(bar.left() + bar.size.width * x, bar.center().y);
        film.hand
            .simulate_mouse_move(at, None, Modifiers::default());
        let wanted = if x < 0.5 { 1 } else { 2 };
        film.wait(|view| view.small.count() == wanted);
    }
}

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
