//! Tests of the buttons that guests of a presentation can press.

use onyx_guests::Settings;
use onyx_guests::talk::Hue;
use onyx_ui::ActiveSettings as _;

use super::*;

/// The words of all buttons, and the colour of the first.
fn own(cx: &mut TestAppContext) -> (Vec<String>, Option<Hue>) {
    cx.run_until_parked();
    let signals = cx.update(|cx| cx.settings::<Settings>().signals);
    let words = signals.all().iter().map(|it| it.words.to_string());
    (words.collect(), signals.all().first().map(|it| it.hue))
}

#[gpui_kit::test]
async fn the_speaker_makes_the_buttons_of_guests(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, _) = open(tree.path(), cx).await;
    cx.simulate_keystrokes(window, main_key!(","));
    cx.simulate_input(window, "signal");
    assert!(shows(window, "Words of Signal 3", cx));
    click(window, "Red for Signal 1", cx);
    assert_eq!(own(cx).1, Some(Hue::Red));

    // The words of the others move up with them, also into a field that is empty.
    click(window, "Words of Signal 1", cx);
    cx.simulate_keystrokes(window, main_key!("a"));
    cx.simulate_keystrokes(window, "backspace");
    assert_eq!(own(cx).0[0], "5 minutes left", "nothing says nothing");
    click(window, "Remove Signal 1", cx);
    assert!(!shows(window, "Words of Signal 3", cx));
    click(window, "Words of Signal 1", cx);
    cx.simulate_keystrokes(window, "end");
    cx.simulate_input(window, "!");
    assert_eq!(own(cx).0, ["Louder, please!", "Question"]);

    click(window, "Add a signal", cx);
    click(window, "Words of Signal 3", cx);
    cx.simulate_keystrokes(window, main_key!("a"));
    cx.simulate_input(window, "Somebody in the last row has asked");
    assert_eq!(own(cx).0[2], "Somebody in the last row has a");
    click(window, "Reset “Signals”", cx);
    assert_eq!(own(cx).0, ["5 minutes left", "Louder, please", "Question"]);
}
