//! The row above the text: the way to the file, and what can be done with it.
//!
//! Only saving and finding have a button of their own. The rest is in a menu, so
//! that the row stays calm. Everything sends the same commands as the keys do.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Indent, Outdent, Redo, Replace, Search, Undo};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Action, Anchor, Context, Focusable as _, Role, WeakEntity, div, px};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{EditorEvent, EditorView};
use crate::actions::{CONTEXT, GoToLine, Save, ToggleWrap};

/// The key context of the text itself.
const TEXT: &str = "Input";

impl EditorView {
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let unsaved = self.is_unsaved(cx);
        let save = Self::tool("save", IconName::Save, "Save", Save, CONTEXT, cx);
        let find = Self::tool("find", IconName::Search, "Find", Search, TEXT, cx);
        let view = cx.weak_entity();
        let more = Button::new("more")
            .ghost()
            .small()
            .icon(IconName::Ellipsis)
            .accessibility_label("More")
            .tooltip("More")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| fill(menu, &view, cx));
        div()
            .id("text-tools")
            .role(Role::Toolbar)
            .aria_label("Text tools")
            .test_support()
            .flex_none()
            .h(px(40.0))
            .px(space::SMALL)
            .flex()
            .items_center()
            .gap(space::TIGHT)
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(self.crumbs(cx))
            .child(save.disabled(!unsaved))
            .child(find)
            .child(more)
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
        Button::new(id)
            .ghost()
            .small()
            .flex_none()
            .icon(icon)
            .accessibility_label(words)
            .tooltip_with_action(words, &command, Some(context))
            .on_click(cx.listener(move |view, _, window, cx| {
                window.focus(&view.editor.focus_handle(cx), cx);
                window.dispatch_action(command.boxed_clone(), cx);
            }))
    }
}

/// Everything that has no button.
fn fill(menu: PopupMenu, view: &WeakEntity<EditorView>, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let Some(editor) = view.upgrade() else {
        return menu;
    };
    let editor = editor.read(cx);
    let view = view.clone();
    let elsewhere = PopupMenuItem::new("Open with its usual app")
        .icon(IconName::ExternalLink)
        .on_click(move |_, _, cx| {
            // Fails only while the tab closes.
            let _ = view.update(cx, |view, cx| {
                cx.emit(EditorEvent::OtherAppWanted(view.path.clone()));
            });
        });
    let (less, more) = (IconName::ListIndentDecrease, IconName::ListIndentIncrease);
    menu.action_context(editor.editor.focus_handle(cx))
        .menu_with_icon("Undo", IconName::Undo2, Box::new(Undo))
        .menu_with_icon("Do again", IconName::Redo2, Box::new(Redo))
        .separator()
        .menu_with_icon("Replace", IconName::Replace, Box::new(Replace))
        .menu_with_icon("Go to a line", IconName::ListOrdered, Box::new(GoToLine))
        .separator()
        .menu_with_icon("Move to the left", less, Box::new(Outdent))
        .menu_with_icon("Move to the right", more, Box::new(Indent))
        .menu_with_check("Break long lines", editor.wraps, Box::new(ToggleWrap))
        .separator()
        .item(elsewhere)
}
