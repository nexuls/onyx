//! Puts the view together: the screen, and what can be done with it.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Axis, Context, ElementInputHandler, Hsla, MouseButton, MouseMoveEvent,
    MouseUpEvent, Role, SharedString, Window, canvas, div, px,
};
use onyx_theme::Palette;
use onyx_ui::components::{Room, word_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, FileTarget as _, MenuCommands as _, ToHsla as _, edge_fade};

use super::grid::Grid;
use super::paint::Paint;
use super::{State, TerminalView};
use crate::actions::{CONTEXT, CopyText, LookBack, LookForward, PasteText, SelectEverything};
use crate::looks;

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        if let Some(terminal) = self.terminal() {
            let colors = looks::colors(&palette);
            let repaint = terminal.set_colors(colors);
            if repaint || self.stale {
                self.screen = Rc::new(terminal.screen());
                self.stale = false;
            }
        }
        self.blink(window, cx);
        let body = match &self.state {
            State::Failed(error) => Self::failure(error.clone(), &palette, cx),
            State::Starting(_) | State::Running { .. } | State::Ended => {
                self.drawing(&palette, window, cx).into_any_element()
            }
        };
        let ended = matches!(self.state, State::Ended);
        let view = cx.weak_entity();
        div()
            .id("terminal")
            .role(Role::Terminal)
            .aria_label("Terminal")
            .test_support()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .cursor_text()
            .on_key_down(cx.listener(Self::press))
            .on_action(cx.listener(|view, _: &CopyText, _, cx| view.copy(cx)))
            .on_action(cx.listener(|view, _: &PasteText, _, cx| view.paste_clipboard(cx)))
            .on_action(cx.listener(|view, _: &SelectEverything, _, cx| {
                view.look_around(cx, onyx_terminal::Terminal::select_everything);
            }))
            .on_action(cx.listener(|view, _: &LookBack, _, cx| {
                view.look_around(cx, |terminal| terminal.scroll_page(true));
            }))
            .on_action(cx.listener(|view, _: &LookForward, _, cx| {
                view.look_around(cx, |terminal| terminal.scroll_page(false));
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::mouse_down))
            .on_scroll(cx.listener(|view, event, _, cx| view.scroll(event, cx)))
            .take_files(
                |_, _| true,
                move |files, window, cx| {
                    // Fails when the tab has been closed.
                    let _ = view.update(cx, |view, cx| {
                        view.type_paths(files.items.iter());
                        window.focus(&view.focus, cx);
                        cx.notify();
                    });
                },
            )
            .child(body)
            .children(ended.then(|| Self::epilogue(&palette, cx)))
            .children((self.screen.below > 0).then(|| Self::way_back(cx)))
            .context_menu(|menu, _, _| {
                menu.command("Copy", IconName::Copy, CopyText)
                    .command("Paste", IconName::ClipboardPaste, PasteText)
                    .command("Select everything", IconName::ListChecks, SelectEverything)
            })
    }
}

impl TerminalView {
    fn look_around(&mut self, cx: &mut Context<Self>, act: impl FnOnce(&onyx_terminal::Terminal)) {
        if let Some(terminal) = self.terminal() {
            act(terminal);
            self.stale = true;
            cx.notify();
        }
    }

    fn drawing(
        &self,
        palette: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let view = cx.entity();
        let painted = view.clone();
        let screen = Rc::clone(&self.screen);
        let focused = self.focus.is_focused(window) && window.is_window_active();
        let composed = self.composed.clone();
        let cursor_is_off = self.cursor_is_off;
        let surface = palette.sheet.hsla();
        let palette = palette.clone();
        let focus = self.focus.clone();
        let picture = canvas(
            move |area, window, cx| {
                let grid = Grid::new(area, window, cx);
                if view.read(cx).grid.as_ref() != Some(&grid) {
                    // Nothing can ask for another frame while one is drawn.
                    let (view, grid) = (view.clone(), grid.clone());
                    window.defer(cx, move |window, cx| {
                        view.update(cx, |view, cx| view.place(grid, window, cx));
                    });
                }
                grid
            },
            move |area, grid, window, cx| {
                let input = ElementInputHandler::new(area, painted.clone());
                window.handle_input(&focus, input, cx);
                let mut paint = Paint {
                    grid: &grid,
                    palette: &palette,
                    window,
                    cx,
                };
                paint.screen(&screen, focused, cursor_is_off, composed.as_ref());
                // Heard everywhere, since the mouse may leave while it chooses.
                let moved = painted.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() && event.pressed_button.is_some() && !cx.has_active_drag() {
                        moved.update(cx, |view, cx| view.mouse_move(event, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble()
                        && (painted.read(cx).selecting || area.contains(&event.position))
                    {
                        painted.update(cx, |view, cx| view.mouse_up(event, cx));
                    }
                });
            },
        );
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .p(space::SMALL)
            .child(picture.size_full())
            .children(self.fade(surface))
    }

    /// Over the lines only: some of the area below them is left when not all of
    /// another one fits.
    #[allow(clippy::cast_precision_loss, reason = "a screen has few lines")]
    fn fade(&self, surface: Hsla) -> Option<impl IntoElement + use<>> {
        let line = self.grid.as_ref()?.cell.height;
        let height = |lines: usize| line * lines as f32;
        let beyond = (height(self.screen.above), height(self.screen.below));
        let fade = edge_fade(Axis::Vertical, surface, move |_| beyond);
        let lines = div()
            .absolute()
            .top(space::SMALL)
            .left(space::SMALL)
            .right(space::SMALL);
        Some(lines.h(height(self.screen.rows.len())).child(fade))
    }

    /// The shell is over, and nobody has left it.
    fn epilogue(palette: &Palette, cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .p(space::SMALL)
            .flex()
            .items_center()
            .gap(space::MEDIUM)
            .border_t_1()
            .border_color(palette.hairline.hsla())
            .text_sm()
            .text_color(palette.muted.hsla())
            .child("The shell has ended.")
            .child(Self::again(cx))
    }

    fn again(cx: &Context<Self>) -> Button {
        word_button("again", "Start again", Room::Bar)
            .on_click(cx.listener(|view, _, window, cx| view.restart(window, cx)))
    }

    fn failure(error: SharedString, palette: &Palette, cx: &Context<Self>) -> AnyElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(space::MEDIUM)
            .p(space::LARGE)
            .text_color(palette.muted.hsla())
            .child(Icon::new(IconName::SquareTerminal).with_size(px(40.0)))
            .child(
                div()
                    .text_color(palette.text.hsla())
                    .child("There is no terminal"),
            )
            .child(div().text_sm().text_center().child(error))
            .child(Self::again(cx))
            .into_any_element()
    }

    /// Shows that this is not the end, and leads there.
    fn way_back(cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .absolute()
            .bottom(space::MEDIUM)
            .right(space::MEDIUM)
            .child(
                word_button("to-the-end", "To the end", Room::Bar)
                    .primary()
                    .icon(IconName::ArrowDown)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.look_around(cx, onyx_terminal::Terminal::scroll_to_end);
                    })),
            )
    }
}
