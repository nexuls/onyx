//! The row of buttons above the text.
//!
//! Every button does what a key does as well. It gives the keys back to the text
//! and sends the command there, so there is only one way in which things happen.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Indent, Outdent, Redo, Replace, Search, Undo};
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Action, Context, Focusable as _, Role, div, px};
use onyx_ui::tokens::space;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::{EditorEvent, EditorView};
use crate::actions::{CONTEXT, GoToLine, Save, ToggleWrap};

/// The key context of the text itself.
const TEXT: &str = "Input";

impl EditorView {
    pub(super) fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = cx.strata().palette();
        let line = || div().flex_none().w(px(1.0)).h(px(16.0)).mx(space::TIGHT);
        let line = || line().bg(palette.hairline.hsla());
        let unsaved = self.is_unsaved(cx);
        let own = Some(CONTEXT);
        let text = Some(TEXT);
        let save = Self::tool("save", IconName::Save, "Save", Save, own, cx);
        let undo = Self::tool("undo", IconName::Undo2, "Undo", Undo, text, cx);
        let redo = Self::tool("redo", IconName::Redo2, "Do again", Redo, text, cx);
        let find = Self::tool("find", IconName::Search, "Find", Search, text, cx);
        let replace = Self::tool("replace", IconName::Replace, "Replace", Replace, text, cx);
        let line_number = IconName::ListOrdered;
        let go = Self::tool("go", line_number, "Go to a line", GoToLine, own, cx);
        let less = IconName::ListIndentDecrease;
        let less = Self::tool("outdent", less, "Move to the left", Outdent, text, cx);
        let more = IconName::ListIndentIncrease;
        let more = Self::tool("indent", more, "Move to the right", Indent, text, cx);
        let wrap = IconName::TextWrap;
        let wrap = Self::tool("wrap", wrap, "Break long lines", ToggleWrap, own, cx);
        let elsewhere = Button::new("elsewhere")
            .ghost()
            .small()
            .icon(IconName::ExternalLink)
            .tooltip("Open with its usual app")
            .on_click(cx.listener(|view, _, _, cx| {
                cx.emit(EditorEvent::OtherAppWanted(view.path.clone()));
            }));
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
            .gap(px(2.0))
            // In a narrow pane the rest can be scrolled to.
            .overflow_x_scroll()
            .border_b_1()
            .border_color(palette.hairline.hsla())
            .child(save.disabled(!unsaved))
            .child(line())
            .child(undo)
            .child(redo)
            .child(line())
            .child(find)
            .child(replace)
            .child(go)
            .child(line())
            .child(less)
            .child(more)
            .child(wrap.selected(self.wraps))
            .child(div().flex_1())
            .child(elsewhere)
    }

    /// A button for a command. `context` is where its key works.
    fn tool(
        id: &'static str,
        icon: IconName,
        words: &'static str,
        command: impl Action + Clone,
        context: Option<&str>,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(id)
            .ghost()
            .small()
            .flex_none()
            .icon(icon)
            .accessibility_label(words)
            .tooltip_with_action(words, &command, context)
            .on_click(cx.listener(move |view, _, window, cx| {
                window.focus(&view.editor.focus_handle(cx), cx);
                window.dispatch_action(command.boxed_clone(), cx);
            }))
    }
}
