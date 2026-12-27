//! The keys of the player, which are those of `YouTube`, and what the list of shortcuts says
//! about them.

use gpui_kit::{Action, App, KeyBinding, actions};
use onyx_ui::{Shortcut, ShortcutGroup};

/// Set on every player.
pub const CONTEXT: &str = "Player";

actions!(
    player,
    [
        TogglePlay,
        /// The same with a key that can be held to go twice as fast.
        PressSpace,
        /// By 10 seconds.
        LongBack,
        LongOn,
        /// By 5 seconds.
        ShortBack,
        ShortOn,
        Louder,
        Quieter,
        ToggleSound,
        GoToBeginning,
        GoToEnd,
        PreviousPicture,
        NextPicture,
        Slower,
        Faster,
        PreviousChapter,
        NextChapter,
        /// Of the folder.
        PreviousFile,
        NextFile,
        /// What happens at the end.
        ToggleRepeat,
        ToggleNext,
        /// Brings quiet and loud parts closer together.
        ToggleEven,
        /// Shows what the film costs.
        ToggleStats,
        ToggleSubtitles,
        LargerSubtitles,
        SmallerSubtitles,
        /// How strong their letters are, and the ground behind them.
        TurnLetters,
        TurnGround,
        /// Fills the window.
        ToggleTheatre,
        /// Fills the screen.
        ToggleFullScreen,
        /// Goes on in a corner of the window.
        ToggleSmall,
        /// Goes back to the usual size.
        LeaveLarge
    ]
);

/// Goes to so many tenths of the whole.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = player, no_json)]
pub(crate) struct GoToTenth(pub(crate) u8);

/// Plays at one of the speeds, counted from the slowest.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = player, no_json)]
pub(crate) struct ChooseSpeed(pub(crate) usize);

/// Plays one of the sounds of the film.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = player, no_json)]
pub(crate) struct ChooseTrack(pub(crate) usize);

/// Shows some of the subtitles, counted from the first, or none.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = player, no_json)]
pub(crate) struct ChooseSubtitles(pub(crate) Option<usize>);

/// Binds the keys. Call once at the start.
pub fn init(cx: &mut App) {
    let player = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("space", PressSpace, player),
        KeyBinding::new("k", TogglePlay, player),
        KeyBinding::new("j", LongBack, player),
        KeyBinding::new("l", LongOn, player),
        KeyBinding::new("left", ShortBack, player),
        KeyBinding::new("right", ShortOn, player),
        KeyBinding::new("up", Louder, player),
        KeyBinding::new("down", Quieter, player),
        KeyBinding::new("m", ToggleSound, player),
        KeyBinding::new("home", GoToBeginning, player),
        KeyBinding::new("end", GoToEnd, player),
        KeyBinding::new(",", PreviousPicture, player),
        KeyBinding::new(".", NextPicture, player),
        KeyBinding::new("<", Slower, player),
        KeyBinding::new(">", Faster, player),
        KeyBinding::new("ctrl-left", PreviousChapter, player),
        KeyBinding::new("ctrl-right", NextChapter, player),
        KeyBinding::new("shift-p", PreviousFile, player),
        KeyBinding::new("shift-n", NextFile, player),
        KeyBinding::new("c", ToggleSubtitles, player),
        KeyBinding::new("+", LargerSubtitles, player),
        KeyBinding::new("=", LargerSubtitles, player),
        KeyBinding::new("-", SmallerSubtitles, player),
        KeyBinding::new("o", TurnLetters, player),
        KeyBinding::new("w", TurnGround, player),
        KeyBinding::new("t", ToggleTheatre, player),
        KeyBinding::new("f", ToggleFullScreen, player),
        KeyBinding::new("i", ToggleSmall, player),
        KeyBinding::new("escape", LeaveLarge, player),
    ]);
    let tenths = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    cx.bind_keys(
        (0..)
            .zip(tenths)
            .map(|(tenth, key)| KeyBinding::new(key, GoToTenth(tenth), player)),
    );
}

/// The commands of the player, in words.
#[must_use]
pub fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "Films and music",
        shortcuts: vec![
            Shortcut::new("Play or pause", TogglePlay),
            Shortcut::new("The same, and twice as fast while it is held", PressSpace),
            Shortcut::new("10 seconds back or on", LongBack).and(LongOn),
            Shortcut::new("5 seconds back or on", ShortBack).and(ShortOn),
            Shortcut::new("Louder or quieter", Louder).and(Quieter),
            Shortcut::new("Sound on or off", ToggleSound),
            Shortcut::through("Go to a tenth of the film", GoToTenth(0), GoToTenth(9)),
            Shortcut::new("Beginning or end", GoToBeginning).and(GoToEnd),
            Shortcut::new("Previous or next picture", PreviousPicture).and(NextPicture),
            Shortcut::new("Slower or faster", Slower).and(Faster),
            Shortcut::new("Previous or next chapter", PreviousChapter).and(NextChapter),
            Shortcut::new("Previous or next file of the folder", PreviousFile).and(NextFile),
            Shortcut::new("Subtitles on or off", ToggleSubtitles),
            Shortcut::new("Larger or smaller subtitles", LargerSubtitles).and(SmallerSubtitles),
            Shortcut::new("Strength of the letters of subtitles", TurnLetters),
            Shortcut::new("Strength of the ground behind them", TurnGround),
            Shortcut::new("Fill the window", ToggleTheatre),
            Shortcut::new("Fill the screen", ToggleFullScreen),
            Shortcut::new("Small player in the corner, or back", ToggleSmall),
            Shortcut::new("Back to the usual size, or to the files", LeaveLarge),
        ],
    }
}
