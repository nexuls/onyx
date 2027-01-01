//! The row above the text: the way to the file, and what can be done with it.
//!
//! Only saving and finding have a button of their own. The rest is in a menu, so
//! that the row stays calm. Everything sends the same commands as the keys do.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Indent, Outdent, Redo, Replace, Search, Undo};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu};
use gpui_kit::prelude::*;
use gpui_kit::{Action, Anchor, Context, Focusable as _, Role, WeakEntity, div, px};
use onyx_core::AbsPath;
use onyx_editor::Settings;
use onyx_ui::components::{Available as _, Room, icon_button};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveSettings as _, MenuCommands as _, menu_row};

use super::{EditorEvent, EditorView, Way};
use crate::actions::{CONTEXT, GoToLine, Save, ToggleWrap, TurnPage};

/// The key context of the text itself.
const TEXT: &str = "Input";

impl EditorView {
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let unsaved = self.is_unsaved(cx);
        let is_page = self.is_page();
        let (is_alone, offers_tab) = match self.way {
            Way::Whole | Way::From(..) => (true, false),
            Way::Beside => (false, true),
            Way::Card => (false, false),
        };
        let (side, words) = if is_page {
            (IconName::Code, "Edit the source")
        } else {
            (IconName::BookOpen, "Show the page")
        };
        let side = self.page.as_ref().map(|_| {
            icon_button("side", side, Room::Row)
                .accessibility_label(words)
                .tooltip_with_action(words, &TurnPage, Some(CONTEXT))
                .on_click(cx.listener(|view, _, window, cx| {
                    view.turn_page(window, cx);
                    window.focus(&view.focus_handle(cx), cx);
                }))
        });
        let browser = is_web_page(&self.path).then(|| {
            icon_button("as-page", IconName::Globe, Room::Row)
                .accessibility_label("View as a page")
                .tooltip("View as a page")
                .on_click(cx.listener(|view, _, _, cx| {
                    cx.emit(EditorEvent::PageWanted(view.path.clone()));
                }))
        });
        let tab = offers_tab.then(|| {
            icon_button("in-a-tab", IconName::SquareArrowOutUpRight, Room::Row)
                .accessibility_label("Open in a tab")
                .tooltip("Open in a tab")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(EditorEvent::TabWanted)))
        });
        // Beside the files there is no way to them, and room for more.
        let steps = (!is_alone && !is_page).then(|| {
            let undo = Self::tool("undo", IconName::Undo2, "Undo", Undo, TEXT, cx);
            let redo = Self::tool("redo", IconName::Redo2, "Do again", Redo, TEXT, cx);
            vec![undo, redo]
        });
        let save = Self::tool("save", IconName::Save, "Save", Save, CONTEXT, cx);
        let find = Self::tool("find", IconName::Search, "Find", Search, TEXT, cx);
        let view = cx.weak_entity();
        let more = icon_button("more", IconName::Ellipsis, Room::Row)
            .accessibility_label("More")
            .tooltip("More")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| fill(menu, &view, cx));
        div()
            .id("text-tools")
            .role(Role::Toolbar)
            .aria_label("Text tools")
            .test_support()
            .flex_none()
            .h(px(28.0))
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .when(is_alone, |tools| tools.child(self.crumbs(cx)))
            .children(steps.into_iter().flatten())
            .when(!is_alone, |tools| tools.child(div().flex_1()))
            .children(side)
            .children(browser)
            .child(save.available(unsaved))
            // They act on the source.
            .when(!is_page, |tools| tools.child(find).child(more))
            .children(tab)
    }

    /// A button for a command. `context` is where its key works.
    fn tool(
        id: &'static str,
        icon: IconName,
        words: &'static str,
        command: impl Action + Clone,
        context: &str,
        cx: &Context<Self>,
    ) -> Button {
        icon_button(id, icon, Room::Row)
            .accessibility_label(words)
            .tooltip_with_action(words, &command, Some(context))
            .on_click(cx.listener(move |view, _, window, cx| {
                window.focus(&view.editor.focus_handle(cx), cx);
                window.dispatch_action(command.boxed_clone(), cx);
            }))
    }
}

/// Whether browsers show the file as a page, by its name.
fn is_web_page(file: &AbsPath) -> bool {
    let ending = file.as_path().extension();
    ["html", "htm", "xhtml"]
        .iter()
        .any(|page| ending.is_some_and(|ending| ending.eq_ignore_ascii_case(page)))
}

/// Everything that has no button.
fn fill(menu: PopupMenu, view: &WeakEntity<EditorView>, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let Some(editor) = view.upgrade() else {
        return menu;
    };
    let editor = editor.read(cx);
    let view = view.clone();
    let elsewhere = menu_row("Open with its usual app", IconName::SquareArrowOutUpRight).on_click(
        move |_, _, cx| {
            // Fails only while the tab closes.
            let _ = view.update(cx, |view, cx| {
                cx.emit(EditorEvent::OtherAppWanted(view.path.clone()));
            });
        },
    );
    let (less, more) = (IconName::ListIndentDecrease, IconName::ListIndentIncrease);
    menu.action_context(editor.editor.focus_handle(cx))
        .command("Undo", IconName::Undo2, Undo)
        .command("Do again", IconName::Redo2, Redo)
        .separator()
        .command("Replace", IconName::Replace, Replace)
        .command("Go to a line", IconName::ListOrdered, GoToLine)
        .separator()
        .command("Move to the left", less, Outdent)
        .command("Move to the right", more, Indent)
        .switch(
            "Break long lines",
            IconName::TextWrap,
            cx.settings::<Settings>().wraps,
            ToggleWrap,
        )
        .separator()
        .row(elsewhere)
}
