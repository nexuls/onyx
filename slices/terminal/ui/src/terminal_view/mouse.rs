//! The mouse chooses text, unless the program wants it for itself. Shift always
//! chooses.

use gpui_kit::{ClipboardItem, Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent};
use gpui_kit::{MouseUpEvent, Pixels, Point, ScrollEvent, Window};
use onyx_terminal::{Held, MouseAct, MouseKey, Place, SelectBy, Settings};
use onyx_ui::ActiveSettings as _;

use super::TerminalView;

impl TerminalView {
    pub(super) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        let Some(place) = self.place_of(event.position) else {
            return;
        };
        if self.report(event.button, MouseAct::Press, place, event.modifiers) {
            return;
        }
        match event.button {
            MouseButton::Left => {
                let by = match event.click_count {
                    2 => SelectBy::Word,
                    3 => SelectBy::Line,
                    _ => SelectBy::Character,
                };
                if let Some(terminal) = self.terminal() {
                    terminal.select(by, place);
                    self.selecting = true;
                    self.stale = true;
                    cx.notify();
                }
            }
            #[cfg(target_os = "linux")]
            MouseButton::Middle => {
                let chosen = cx.read_from_primary().and_then(|item| item.text());
                if let Some(text) = chosen {
                    self.paste_text(&text, cx);
                }
            }
            _ => {}
        }
    }

    pub(super) fn mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(button) = event.pressed_button else {
            self.selecting = false;
            return;
        };
        let Some(place) = self.place_of(event.position) else {
            return;
        };
        if !self.selecting {
            self.report(button, MouseAct::Drag, place, event.modifiers);
            return;
        }
        if let (Some(terminal), Some(grid)) = (self.terminal(), &self.grid) {
            // Beyond the edge there is more to choose.
            if event.position.y < grid.area.top() {
                terminal.scroll(1);
            } else if event.position.y > grid.area.bottom() {
                terminal.scroll(-1);
            }
            terminal.select_to(place);
            self.stale = true;
            cx.notify();
        }
    }

    pub(super) fn mouse_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.selecting) {
            let Some(text) = self.terminal().and_then(onyx_terminal::Terminal::selected) else {
                return;
            };
            if cx.settings::<Settings>().copies_chosen && !text.is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
            }
            // Everywhere on Linux, chosen text can be pasted with the middle button.
            #[cfg(target_os = "linux")]
            cx.write_to_primary(ClipboardItem::new_string(text));
        } else if let Some(place) = self.place_of(event.position) {
            self.report(event.button, MouseAct::Release, place, event.modifiers);
        }
    }

    pub(super) fn scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let (Some(grid), Some(place)) = (&self.grid, self.place_of(event.position)) else {
            return;
        };
        let line = grid.cell.height;
        let delta = match event.delta {
            gpui_kit::ScrollDelta::Lines(lines) => line * lines.y,
            gpui_kit::ScrollDelta::Pixels(pixels) => pixels.y,
        };
        self.scrolled += delta;
        #[allow(clippy::cast_possible_truncation, reason = "only whole lines count")]
        let lines = (self.scrolled / line) as i32;
        if lines == 0 {
            return;
        }
        #[allow(clippy::cast_precision_loss, reason = "it was a small number before")]
        let whole = line * lines as f32;
        self.scrolled -= whole;
        let key = if lines > 0 {
            MouseKey::WheelUp
        } else {
            MouseKey::WheelDown
        };
        let held = held(event.modifiers);
        let Some(terminal) = self.terminal() else {
            return;
        };
        let taken = !event.modifiers.shift
            && (0..lines.abs()).all(|_| terminal.mouse(key, MouseAct::Press, place, held));
        if !taken {
            terminal.scroll(lines);
        }
        self.stale = true;
        cx.notify();
    }

    /// Whether the program has taken it.
    fn report(&self, button: MouseButton, act: MouseAct, place: Place, with: Modifiers) -> bool {
        let key = match button {
            MouseButton::Left => MouseKey::Left,
            MouseButton::Middle => MouseKey::Middle,
            // Has a menu here.
            MouseButton::Right | MouseButton::Navigate(_) => return false,
        };
        let terminal = self.terminal().filter(|_| !with.shift);
        terminal.is_some_and(|terminal| terminal.mouse(key, act, place, held(with)))
    }

    fn place_of(&self, position: Point<Pixels>) -> Option<Place> {
        self.grid.as_ref().map(|grid| grid.place(position))
    }
}

const fn held(modifiers: Modifiers) -> Held {
    Held {
        shift: modifiers.shift,
        alt: modifiers.alt,
        control: modifiers.control,
    }
}
