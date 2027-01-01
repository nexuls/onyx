//! The choice between the parts of the sidebar in Geode. Each is an icon that names
//! itself below the pointer, above a line that marks which one is in front.

use gpui_kit::assets::IconName;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::base::motion::transition;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, ElementId, EntityId, Pixels, Role, Toggled, WeakEntity, Window, div, px, relative,
    transparent_black,
};
use onyx_git_ui::OpenRepository;
use onyx_ui::tokens::{PaneSizes as _, button, motion, radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, hover_on_base, with_key};
use onyx_workbench::SidePart;

use super::Shell;

/// How thick the mark is on the line.
const MARK: Pixels = px(2.0);

#[derive(Clone, Copy)]
struct Part {
    side: SidePart,
    name: &'static str,
    about: &'static str,
    icon: IconName,
}

const PARTS: [Part; 3] = [
    Part {
        side: SidePart::Files,
        name: "Files",
        about: "Files",
        icon: IconName::FolderTree,
    },
    Part {
        side: SidePart::Changes,
        name: "Changes",
        about: "Changes: what is not committed",
        icon: IconName::FileDiff,
    },
    Part {
        side: SidePart::History,
        name: "History",
        about: "History: all commits",
        icon: IconName::RotateCcwClock,
    },
];

/// `owner` is the view whose sidebar this is. Two of them can be drawn at once, and must
/// not share the movement of the mark.
pub(super) fn side_menu(
    current: SidePart,
    owner: EntityId,
    shell: &WeakEntity<Shell>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let place = PARTS.iter().position(|part| part.side == current);
    #[expect(clippy::cast_precision_loss, reason = "there are three")]
    let share = |count: usize| count as f32 / PARTS.len() as f32;
    let id = ElementId::from(("side-mark", owner));
    let target = share(place.unwrap_or_default());
    let at = transition(id, target, motion::slow(), window, cx);
    let mark = div()
        .absolute()
        .bottom_0()
        .left(relative(at))
        .w(relative(share(1)))
        .h(MARK)
        .bg(palette.accent.hsla());
    let parts = PARTS.map(|part| item(part, current, shell, cx).into_any_element());
    div()
        .flex_none()
        .pl(space::SMALL)
        .pr(space::SMALL + cx.strata().panes.beside_sidebar())
        .border_b_1()
        .border_color(palette.hairline.hsla())
        .child(
            div()
                .id("side-menu")
                .role(Role::RadioGroup)
                .aria_label("Shown in the sidebar")
                .relative()
                .flex()
                .pb(space::TIGHT + MARK)
                .children(parts)
                .child(mark),
        )
}

fn item(
    part: Part,
    current: SidePart,
    shell: &WeakEntity<Shell>,
    cx: &App,
) -> impl IntoElement + use<> {
    let palette = cx.strata().palette();
    let (text, accent) = (palette.text.hsla(), palette.accent.hsla());
    let hover = hover_on_base(&palette);
    let Part {
        side,
        name,
        about,
        icon,
    } = part;
    let is_current = side == current;
    // From the files, the key for git leads to the changes.
    let has_key = side == SidePart::Changes && current == SidePart::Files;
    let shell = shell.clone();
    div()
        .id(name)
        .role(Role::RadioButton)
        .aria_label(name)
        .aria_toggled(if is_current {
            Toggled::True
        } else {
            Toggled::False
        })
        .tab_index(0)
        .flex_1()
        .h(button::BAR)
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL)
        .border_1()
        .border_color(transparent_black())
        .focus_visible(|item| item.border_color(accent))
        .text_color(if is_current {
            text
        } else {
            palette.muted.hsla()
        })
        .hover(|item| item.bg(hover).text_color(text))
        .cursor_pointer()
        .tooltip(move |window, cx| {
            let tip = if has_key {
                with_key(about, &OpenRepository, cx)
            } else {
                about.into()
            };
            Tooltip::new(tip).build(window, cx)
        })
        .on_click(move |_, window, cx| {
            // Fails only while the window closes.
            let _ = shell.update(cx, |shell, cx| shell.show_side(side, window, cx));
        })
        .child(Icon::new(icon).with_size(px(16.0)))
        .test_support()
}
