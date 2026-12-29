//! The keys of a talk. Clickers send some of them: Page Down, Page Up, `B`, Escape.

use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, KeyBinding, KeyDownEvent, Window, actions};
use onyx_preview::{Move, Shade, TalkCommand, Tool};
use onyx_ui::{Shortcut, ShortcutGroup, main_key};

use super::Presentation;
use super::windows::Part;
use crate::actions::{DOCUMENT, TYPING_IN_DOCUMENT, VIEWER};

/// Set on both views of a talk.
pub(super) const TALK: &str = "Talk";
/// Set instead while words are written on a slide.
pub(super) const TALK_TEXT: &str = "TalkText";

actions!(
    talk,
    [
        /// Shows the document as slides in full screen, from the page in sight.
        Present,
        NextSlide,
        PreviousSlide,
        /// Among all slides, a line down.
        SlideBelow,
        SlideAbove,
        FirstSlide,
        LastSlide,
        /// To the number that was typed, or to the one chosen among all.
        GoToSlide,
        BlackScreen,
        WhiteScreen,
        TakePointer,
        /// Turns the pointer into a red dot.
        ToggleLaser,
        TogglePen,
        ToggleEraser,
        ToggleText,
        /// Takes the shapes, or the next one of them.
        TakeShape,
        UndoDrawing,
        RedoDrawing,
        ClearSlide,
        ClearAllSlides,
        /// Leaves the words on the slide as they were.
        StopWriting,
        /// Shows small pictures of all slides on the left, then below, then not at all.
        MoveStrip,
        /// Puts the toolbox into the next corner.
        MoveToolbox,
        ShowAllSlides,
        /// Goes from the slides to the speaker view, or back.
        ToggleSpeakerView,
        /// Moves the slides to another screen.
        SwapScreens,
        /// Lets the slides fill their screen, or not.
        ToggleFullScreen,
        /// Takes away what is in front of the slide. On the slides it then ends the talk.
        LeaveTalk
    ]
);

pub(crate) fn bind_keys(cx: &mut App) {
    // Not while words are typed in a field that others have put into the speaker view.
    let talk = Some("Talk && !Input");
    let mut keys = Vec::new();
    for place in [VIEWER, DOCUMENT, TYPING_IN_DOCUMENT] {
        keys.push(KeyBinding::new("f5", Present, Some(place)));
        keys.push(KeyBinding::new("shift-f5", Present, Some(place)));
    }
    // From the speaker view to the slides, since the talk goes on already.
    keys.push(KeyBinding::new("f5", Present, talk));
    keys.extend([
        KeyBinding::new("right", NextSlide, talk),
        KeyBinding::new("space", NextSlide, talk),
        KeyBinding::new("pagedown", NextSlide, talk),
        KeyBinding::new("n", NextSlide, talk),
        KeyBinding::new("left", PreviousSlide, talk),
        KeyBinding::new("shift-space", PreviousSlide, talk),
        KeyBinding::new("pageup", PreviousSlide, talk),
        KeyBinding::new("backspace", PreviousSlide, talk),
        KeyBinding::new("down", SlideBelow, talk),
        KeyBinding::new("up", SlideAbove, talk),
        KeyBinding::new("home", FirstSlide, talk),
        KeyBinding::new("end", LastSlide, talk),
        KeyBinding::new("enter", GoToSlide, talk),
        KeyBinding::new("b", BlackScreen, talk),
        KeyBinding::new(".", BlackScreen, talk),
        KeyBinding::new("w", WhiteScreen, talk),
        KeyBinding::new("l", ToggleLaser, talk),
        KeyBinding::new("v", TakePointer, talk),
        KeyBinding::new("d", TogglePen, talk),
        KeyBinding::new("e", ToggleEraser, talk),
        KeyBinding::new("t", ToggleText, talk),
        KeyBinding::new("r", TakeShape, talk),
        KeyBinding::new(main_key!("z"), UndoDrawing, talk),
        KeyBinding::new(main_key!("shift-z"), RedoDrawing, talk),
        KeyBinding::new(main_key!("y"), RedoDrawing, talk),
        KeyBinding::new("c", ClearSlide, talk),
        KeyBinding::new("shift-c", ClearAllSlides, talk),
        KeyBinding::new("escape", StopWriting, Some(TALK_TEXT)),
        KeyBinding::new("s", MoveStrip, talk),
        KeyBinding::new("m", MoveToolbox, talk),
        KeyBinding::new("g", ShowAllSlides, talk),
        KeyBinding::new("p", ToggleSpeakerView, talk),
        KeyBinding::new("x", SwapScreens, talk),
        KeyBinding::new("f", ToggleFullScreen, talk),
        KeyBinding::new("f11", ToggleFullScreen, talk),
        KeyBinding::new("escape", LeaveTalk, talk),
    ]);
    cx.bind_keys(keys);
}

pub(crate) fn shortcuts() -> ShortcutGroup {
    ShortcutGroup {
        title: "Presenting",
        shortcuts: vec![
            Shortcut::new("Present the document from this page", Present),
            Shortcut::new("Previous or next slide", PreviousSlide).and(NextSlide),
            Shortcut::new("Among all slides, a line up or down", SlideAbove).and(SlideBelow),
            Shortcut::new("First or last slide", FirstSlide).and(LastSlide),
            Shortcut::new("Go to the number that was typed", GoToSlide),
            Shortcut::new("Make the screen black, or show the slide", BlackScreen),
            Shortcut::new("Make the screen white, or show the slide", WhiteScreen),
            Shortcut::new("Point with a red dot, or the usual pointer", ToggleLaser)
                .and(TakePointer),
            Shortcut::new("Draw by hand, or erase", TogglePen).and(ToggleEraser),
            Shortcut::new("Write on the slide", ToggleText),
            Shortcut::new("Leave the words as they were", StopWriting),
            Shortcut::new("Draw a shape, or choose the next one", TakeShape),
            Shortcut::new("Undo or redo a drawing", UndoDrawing).and(RedoDrawing),
            Shortcut::new("Clear the drawings of this slide, or of all", ClearSlide)
                .and(ClearAllSlides),
            Shortcut::new("Slides on the left, below, or hidden", MoveStrip),
            Shortcut::new("Move the toolbox to the next corner", MoveToolbox),
            Shortcut::new("Show all slides", ShowAllSlides),
            Shortcut::new(
                "From the slides to the speaker view, or back",
                ToggleSpeakerView,
            ),
            Shortcut::new("Move the slides to another screen", SwapScreens),
            Shortcut::new("Full screen for the slides on or off", ToggleFullScreen),
            Shortcut::new(
                "Put a tool away, or end the talk from the slides",
                LeaveTalk,
            ),
        ],
    }
}

/// Hears the commands in one of the views.
pub(super) fn hear<E: InteractiveElement>(view: E, talk: &Entity<Presentation>, part: Part) -> E {
    macro_rules! commands {
        ($view:expr, $($action:ident => $does:expr;)*) => {
            $view$(.on_action({
                let talk = talk.clone();
                move |_: &$action, _: &mut Window, cx: &mut App| talk.update(cx, $does)
            }))*
        };
    }
    commands!(view,
        NextSlide => |talk, cx| talk.go(Move::On, cx);
        PreviousSlide => |talk, cx| talk.go(Move::Back, cx);
        SlideBelow => |talk, cx| talk.go(Move::Down(talk.columns), cx);
        SlideAbove => |talk, cx| talk.go(Move::Up(talk.columns), cx);
        FirstSlide => |talk, cx| talk.go(Move::First, cx);
        LastSlide => |talk, cx| talk.go(Move::Last, cx);
        GoToSlide => |talk, cx| talk.obey(TalkCommand::Enter, cx);
        BlackScreen => |talk, cx| talk.obey(TalkCommand::ToggleEmpty(Shade::Black), cx);
        WhiteScreen => |talk, cx| talk.obey(TalkCommand::ToggleEmpty(Shade::White), cx);
        TakePointer => |talk, cx| talk.hold(Tool::Pointer, cx);
        ToggleLaser => |talk, cx| talk.take(Tool::Laser, cx);
        TogglePen => |talk, cx| talk.take(Tool::Pen, cx);
        ToggleEraser => |talk, cx| talk.take(Tool::Eraser, cx);
        ToggleText => |talk, cx| talk.take(Tool::Text, cx);
        TakeShape => Presentation::take_shape;
        UndoDrawing => Presentation::undo;
        RedoDrawing => Presentation::redo;
        ClearSlide => Presentation::clear_slide;
        ClearAllSlides => Presentation::clear_all;
        MoveStrip => move |talk, cx| talk.put_strip(part, talk.strip(part).next(), cx);
        MoveToolbox => |talk, cx| talk.arrange(|desk| desk.dock = desk.dock.next(), cx);
        ShowAllSlides => move |talk, cx| talk.toggle_grid(part, cx);
        ToggleSpeakerView => move |talk, cx| talk.go_across(part, cx);
        Present => |talk, cx| talk.show_slides(cx);
        SwapScreens => |talk, cx| talk.move_slides(cx);
        ToggleFullScreen => |talk, cx| talk.toggle_full(cx);
        LeaveTalk => move |talk, cx| talk.leave(part, cx);
    )
}

/// Numbers choose a slide, unless they are written on one.
pub(super) fn hear_digits<E: InteractiveElement>(
    view: E,
    talk: &Entity<Presentation>,
    part: Part,
) -> E {
    let digits = talk.clone();
    view.on_key_down(move |event: &KeyDownEvent, window, cx| {
        if window.context_stack().iter().any(|it| it.contains("Input")) {
            return;
        }
        let key = &event.keystroke;
        if let (false, Ok(digit @ 0..=9)) = (key.modifiers.modified(), key.key.parse::<u8>()) {
            digits.update(cx, |talk, cx| talk.digit(digit, part, cx));
        }
    })
}
