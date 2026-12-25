//! Tells programs about the mouse, if they ask for it.

use alacritty_terminal::term::TermMode;

use crate::{Held, Place};

/// A button, or the wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseKey {
    /// The left button.
    Left,
    /// The one in the middle.
    Middle,
    /// The right button.
    Right,
    /// The wheel, away from the user.
    WheelUp,
    /// The wheel, towards the user.
    WheelDown,
}

/// What happens with a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAct {
    /// It goes down, or the wheel turns by one step.
    Press,
    /// It goes up.
    Release,
    /// The mouse moves while it is down.
    Drag,
}

/// The code for the program, unless it does not want to know this.
pub(crate) fn report(
    key: MouseKey,
    act: MouseAct,
    place: Place,
    held: Held,
    mode: TermMode,
) -> Option<Vec<u8>> {
    let wanted = match act {
        MouseAct::Press | MouseAct::Release => mode.intersects(TermMode::MOUSE_MODE),
        MouseAct::Drag => mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION),
    };
    if !wanted {
        return None;
    }
    let button = match key {
        MouseKey::Left => 0,
        MouseKey::Middle => 1,
        MouseKey::Right => 2,
        MouseKey::WheelUp => 64,
        MouseKey::WheelDown => 65,
    };
    let button = button
        + if act == MouseAct::Drag { 32 } else { 0 }
        + 4 * u8::from(held.shift)
        + 8 * u8::from(held.alt)
        + 16 * u8::from(held.control);
    let (column, row) = (place.column + 1, place.row + 1);
    if mode.contains(TermMode::SGR_MOUSE) {
        let end = if act == MouseAct::Release { 'm' } else { 'M' };
        return Some(format!("\x1b[<{button};{column};{row}{end}").into_bytes());
    }
    // The old code has one byte for each, and no name for the button that goes up.
    let button = if act == MouseAct::Release {
        button | 3
    } else {
        button
    };
    let byte = |number: usize| u8::try_from(number + 32).ok();
    Some(vec![
        0x1b,
        b'[',
        b'M',
        button + 32,
        byte(column)?,
        byte(row)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_hear_only_what_they_ask_for() {
        let place = Place {
            row: 1,
            column: 4,
            right_half: false,
        };
        let held = Held::default();
        let click = TermMode::MOUSE_REPORT_CLICK;
        let modern = click | TermMode::SGR_MOUSE;
        let code = |key, act, mode| report(key, act, place, held, mode);
        let (left, wheel) = (MouseKey::Left, MouseKey::WheelDown);
        assert_eq!(code(left, MouseAct::Press, TermMode::NONE), None);
        assert_eq!(code(left, MouseAct::Drag, modern), None);
        assert_eq!(
            code(left, MouseAct::Press, modern).unwrap(),
            b"\x1b[<0;5;2M"
        );
        assert_eq!(
            code(left, MouseAct::Release, modern).unwrap(),
            b"\x1b[<0;5;2m"
        );
        assert_eq!(
            code(wheel, MouseAct::Press, modern).unwrap(),
            b"\x1b[<65;5;2M"
        );
        let drag = modern | TermMode::MOUSE_DRAG;
        assert_eq!(code(left, MouseAct::Drag, drag).unwrap(), b"\x1b[<32;5;2M");
        assert_eq!(code(left, MouseAct::Press, click).unwrap(), b"\x1b[M %\"");
        assert_eq!(code(left, MouseAct::Release, click).unwrap(), b"\x1b[M#%\"");
    }
}
