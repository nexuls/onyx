//! The name of the folder in Geode, at the top of its sidebar. Pressed, it opens a
//! menu with the others.

use std::collections::HashMap;

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::menu::DropdownMenu;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Selectable, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, Hsla, Interactivity, Role, SharedString, Stateful, StyleRefinement, Window,
    div, px,
};
use onyx_core::AbsPath;
use onyx_ui::tokens::{button, radius, space};
use onyx_ui::{ActiveStrata as _, Hover, Logo, ToHsla as _, hover_on_base, logo};

use super::{Shell, geode_menu};
use crate::tab::name_of;

/// A folder as the user is told about it.
pub(super) struct Named {
    pub(super) folder: AbsPath,
    pub(super) name: SharedString,
    /// The folder around it, when another one has the same name.
    pub(super) around: Option<SharedString>,
}

impl Shell {
    /// The folders that are open in Geode.
    pub(super) fn open_geodes(&self, cx: &App) -> Vec<Named> {
        let geodes = self.memory.read(cx).session().geodes.open();
        named(geodes.iter().map(|geode| geode.folder.clone()).collect())
    }

    /// `folder` is the one whose sidebar this is.
    pub(super) fn geode_picker(
        &self,
        folder: &AbsPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut open = self.open_geodes(cx).into_iter();
        // One that was just closed is still seen while it leaves.
        let (name, around) = open
            .find(|open| open.folder == *folder)
            .map_or_else(|| (name_of(folder), None), |open| (open.name, open.around));
        let palette = cx.strata().palette();
        let (accent, muted) = (palette.accent.hsla(), palette.muted.hsla());
        let hover = Hover::new("geode-picker", window, cx);
        let lit = hover_on_base(&palette);
        let path = SharedString::from(folder.as_path().display().to_string());
        let around = around.map(|around| div().flex_1().truncate().text_color(muted).child(around));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .gap(space::TIGHT)
            .child(div().min_w_0().truncate().child(name.clone()))
            .children(around);
        let base = div()
            .id("geode-picker")
            .role(Role::Button)
            .aria_label(SharedString::from(format!("Folder in Geode: {name}")))
            .tab_index(0)
            .w_full()
            .h(button::OPEN)
            .px(space::SMALL - px(1.0))
            .flex()
            .items_center()
            .gap(space::SMALL)
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .focus_visible(|picker| picker.border_color(accent))
            .bg(lit.opacity(lit.a * hover.amount()))
            .text_sm()
            .cursor_pointer()
            .on_hover(hover.listener())
            .tooltip(move |window, cx| Tooltip::new(path.clone()).build(window, cx))
            .child(logo(Logo::Geode, px(16.0), cx))
            .child(words)
            .child(
                Icon::new(IconName::ChevronDown)
                    .with_size(px(14.0))
                    .text_color(muted),
            );
        let shell = cx.weak_entity();
        let picker = Picker {
            base,
            open: false,
            lit,
        };
        // A column, so that the button takes all of the width.
        div()
            .flex_none()
            .flex()
            .flex_col()
            .pl(space::SMALL)
            .py(space::SMALL)
            .child(picker.dropdown_menu(move |menu, _, cx| geode_menu::fill(menu, &shell, cx)))
    }
}

/// The button, which stays lit while its menu is open.
#[derive(IntoElement)]
struct Picker {
    base: Stateful<Div>,
    open: bool,
    lit: Hsla,
}

impl DropdownMenu for Picker {}

impl Selectable for Picker {
    fn selected(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl Styled for Picker {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl InteractiveElement for Picker {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl RenderOnce for Picker {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { base, open, lit } = self;
        base.aria_expanded(open)
            .when(open, |base| base.bg(lit))
            .test_support()
    }
}

/// Names the folders, so that no two look the same.
fn named(folders: Vec<AbsPath>) -> Vec<Named> {
    let mut times: HashMap<SharedString, usize> = HashMap::new();
    for folder in &folders {
        *times.entry(name_of(folder)).or_default() += 1;
    }
    let name = |folder: AbsPath| {
        let name = name_of(&folder);
        let twice = times.get(&name).is_some_and(|times| *times > 1);
        let around = folder.parent().filter(|_| twice);
        Named {
            around: around.map(|around| name_of(&around)),
            name,
            folder,
        }
    };
    folders.into_iter().map(name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_with_the_same_name_tell_where_they_are() {
        let root = std::env::temp_dir();
        let path = |name: &str| AbsPath::parse(root.join(name)).unwrap();
        let named = named(vec![path("one/src"), path("two/src"), path("docs")]);
        let around: Vec<_> = named.iter().map(|named| named.around.as_deref()).collect();
        assert_eq!(around, [Some("one"), Some("two"), None]);
    }
}
