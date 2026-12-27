//! Draws a folder view and connects its commands.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::{Context, MouseButton, NavigationDirection, Pixels, Role, Window, div, px};
use onyx_browse::{Click, Listing, Step};
use onyx_ui::tokens::space;

use super::{Arrangement, BrowseView, Screen};
use crate::actions::{self, GRID, LIST, VIEW};
use crate::toolbar::{self, ToolPlace, Toolbar};
use crate::{BrowseEvent, list, status};

/// With less, there is hardly room for the buttons of the view itself.
const ROOM_FOR_TOOLS: Pixels = px(240.0);

impl Render for BrowseView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.forget_old_aim(cx);
        self.awaited.next_frame();
        let toolbar = Toolbar {
            can_go_back: self.history.can_go_back(),
            can_go_forward: self.history.can_go_forward(),
            can_go_up: self.folder().parent().is_some(),
            shows_hidden: self.options.show_hidden,
            filters: self.filter.is_some(),
            arrangement: self.arrangement,
        };
        let versioned = self.is_versioned();
        // In narrow panes they would push the others out. The menu has them as well.
        let tools: &[_] = if self.whole_width < ROOM_FOR_TOOLS {
            &[]
        } else {
            &self.tools
        };
        let tools = tools.iter().filter(|tool| match tool.place {
            ToolPlace::Everywhere => true,
            ToolPlace::Versioned => versioned,
        });
        let tools: Vec<_> = tools.collect();
        let body = match &self.screen {
            Screen::Opening { long: false } => div().flex_1().into_any_element(),
            Screen::Opening { long: true } => status::loading(cx),
            Screen::Showing(snapshot) => match &snapshot.listing {
                Listing::Failed(error) => status::failed(error, cx),
                Listing::Ready(rows) if rows.is_empty() => {
                    status::empty(!self.options.filter.is_empty(), rows.hidden, cx)
                }
                Listing::Loading(rows) | Listing::Ready(rows) => {
                    list::list(self, rows.count(), rows.order(), window, cx)
                }
            },
        };
        let field = self.filter.as_ref().map(|field| {
            div()
                .px(space::SMALL)
                .pb(space::SMALL)
                .child(Input::new(&field.input).small().aria_label("Filter"))
        });
        let list = div()
            .id("file-list")
            .role(Role::Table)
            .aria_label("Files")
            .key_context(match self.arrangement {
                Arrangement::List => LIST,
                Arrangement::Grid(_) => GRID,
            })
            .track_focus(&self.focus)
            .test_support()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .on_key_down(cx.listener(Self::type_to_find))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press));
        let list = Self::with_drops(Self::with_band(list, cx), cx)
            .child(body)
            .children(self.target_frame(cx));
        let list = self.with_menu(list, cx);
        let view = div()
            .key_context(VIEW)
            .size_full()
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Back),
                cx.listener(|view, _, _, cx| view.go_back(cx)),
            )
            .on_mouse_down(
                MouseButton::Navigate(NavigationDirection::Forward),
                cx.listener(|view, _, _, cx| view.go_forward(cx)),
            );
        with_commands(view, cx)
            .child(toolbar::toolbar(
                &toolbar,
                self.path_bar.clone(),
                &tools,
                self,
                cx,
            ))
            .children(field)
            .child(self.with_beside(list, cx))
            .children(self.problem_line(cx))
    }
}

/// Connects every action of the view.
fn with_commands<E: InteractiveElement>(element: E, cx: &mut Context<BrowseView>) -> E {
    /// An action that moves the cursor.
    macro_rules! steps {
        ($element:expr, $($action:ident => $click:ident, $step:expr;)*) => {
            $element$(.on_action(cx.listener(|view, _: &actions::$action, _, cx| {
                #[allow(clippy::redundant_closure_call, reason = "gives every step the sizes")]
                let step = ($step)(view.line(), view.page(cx));
                view.step(step, Click::$click, cx);
            })))*
        };
    }
    /// An action that calls one method. A field for a name lies in the list and
    /// lets some keys through, such as Enter, which must not open the file.
    macro_rules! calls {
        ($element:expr, $($action:ident => $method:ident;)*) => {
            $element$(.on_action(cx.listener(|view, _: &actions::$action, _, cx| {
                if view.naming.is_none() {
                    view.$method(cx);
                }
            })))*
        };
    }
    let element = steps!(element,
        CursorUp => Only, |line: isize, _| Step::By(-line);
        CursorDown => Only, |line, _| Step::By(line);
        CursorLeft => Only, |_, _| Step::By(-1);
        CursorRight => Only, |_, _| Step::By(1);
        CursorPageUp => Only, |_, page: isize| Step::By(-page);
        CursorPageDown => Only, |_, page| Step::By(page);
        CursorFirst => Only, |_, _| Step::First;
        CursorLast => Only, |_, _| Step::Last;
        ExtendUp => Range, |line: isize, _| Step::By(-line);
        ExtendDown => Range, |line, _| Step::By(line);
        ExtendLeft => Range, |_, _| Step::By(-1);
        ExtendRight => Range, |_, _| Step::By(1);
        ExtendPageUp => Range, |_, page: isize| Step::By(-page);
        ExtendPageDown => Range, |_, page| Step::By(page);
        ExtendFirst => Range, |_, _| Step::First;
        ExtendLast => Range, |_, _| Step::Last;
    );
    let element = calls!(element,
        SelectAll => select_all;
        Open => open_cursor;
        OpenInNewTab => open_cursor_in_new_tab;
        GoBack => go_back;
        GoForward => go_forward;
        GoUp => go_up;
        ToggleHidden => toggle_hidden;
        ShowList => show_list;
        ShowGrid => show_grid;
        Enlarge => enlarge;
        Shrink => shrink;
    );
    element
        .on_action(cx.listener(|view, _: &actions::QuickPreview, _, cx| view.ask_for_look(cx)))
        .on_action(cx.listener(|view, _: &actions::Refresh, _, cx| {
            view.refresh();
            cx.emit(BrowseEvent::Refreshed);
        }))
        .on_action(
            cx.listener(|view, _: &actions::ClearSelection, window, cx| {
                view.step_out(window, cx);
            }),
        )
        .on_action(cx.listener(|view, _: &actions::Rename, window, cx| view.rename(window, cx)))
        .on_action(cx.listener(|view, _: &actions::EditPath, window, cx| {
            view.path_bar.update(cx, |bar, cx| bar.edit(window, cx));
        }))
        .on_action(cx.listener(|view, _: &actions::FilterEntries, window, cx| {
            view.open_filter(window, cx);
        }))
        .on_action(cx.listener(|view, _: &actions::CloseField, window, cx| {
            view.close_filter(cx);
            window.focus(&view.focus, cx);
        }))
}
