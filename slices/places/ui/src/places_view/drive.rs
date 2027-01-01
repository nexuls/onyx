//! What the line of a drive shows: its icon in its colour, and how much room is left.
//!
//! The free space is what people look for, so it stands beside the name. The rest is
//! in the tooltip.

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Hsla, MouseButton, Pixels, SharedString, Stateful, div, px};
use onyx_core::{AbsPath, Release, Volume, VolumeKind};
use onyx_ui::components::{CapacityBar, Room, icon_button};
use onyx_ui::tokens::{Vein, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::PlacesView;

/// The colours of drives. Coral is left out, because it looks like the warning of a
/// drive that is nearly full. Amber comes last, since it looks a little like that.
const VEINS: [Vein; 4] = [Vein::Jade, Vein::Azure, Vein::Orchid, Vein::Amber];

/// The side of the field around the icon, which is as high as both lines beside it.
const FIELD: Pixels = px(28.0);

/// The lines with a button to take the drive away.
const CAN_GO: &str = "drive that can go";

/// The colour of a drive by its position.
const fn vein_of(position: usize) -> Vein {
    VEINS[position % VEINS.len()]
}

impl PlacesView {
    /// The drives that are mounted, with the colours that they have in the list.
    #[must_use]
    pub fn mounted(&self) -> Vec<(Volume, Vein)> {
        let volumes = self.board.places.volumes.iter().enumerate();
        let volumes = volumes.map(|(position, volume)| (volume.clone(), vein_of(position)));
        volumes.collect()
    }

    /// The drive with this folder, and the colour that it has in the list.
    #[must_use]
    pub fn drive_of(&self, folder: &AbsPath) -> Option<(&Volume, Vein)> {
        let (position, volume) = self.board.volume_of(folder)?;
        Some((volume, vein_of(position)))
    }
}

/// `position` counts the drives. Each keeps its colour as long as the order holds.
pub(super) fn fill_with_drive(
    line: Stateful<Div>,
    volume: &Volume,
    icon: IconName,
    position: usize,
    busy: bool,
    cx: &Context<PlacesView>,
) -> Stateful<Div> {
    let palette = cx.strata().palette();
    let vein = vein_of(position);
    let room = volume.capacity.map(|capacity| {
        let label = format!("Space on {}", volume.name);
        (
            format!("{} free", capacity.free()).into(),
            CapacityBar::new(label, capacity, vein),
        )
    });
    let (free, bar) = room.unzip();
    let beside = if busy {
        Some("Ejecting…".into())
    } else {
        free
    };
    let tip = SharedString::from(about(volume));
    // Without a size there is still something to say, so all drives look alike.
    let without = bar.is_none().then(|| {
        let words = div()
            .text_size(text::SMALL)
            .text_color(palette.muted.hsla());
        words.child(match volume.kind {
            VolumeKind::Network => "On the network",
            VolumeKind::System | VolumeKind::Internal | VolumeKind::Removable => "Size not known",
        })
    });
    arrange(line, field(icon, palette.vein(vein).hsla()))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(if volume.capacity.is_some() {
                    px(5.0)
                } else {
                    px(0.0)
                })
                .child(heading(volume.name.clone().into(), beside, cx))
                .children(bar)
                .children(without),
        )
        .relative()
        .map(|line| match eject(volume, cx).filter(|_| !busy) {
            Some(button) => line.group(CAN_GO).child(button),
            None => line,
        })
}

/// What all drives have in common.
pub(super) fn arrange(line: Stateful<Div>, field: Div) -> Stateful<Div> {
    line.py(space::TIGHT + px(1.0))
        .flex()
        .items_center()
        .gap(space::SMALL + px(2.0))
        .child(field)
}

/// The icon on a field in a weaker form of its colour.
pub(super) fn field(icon: IconName, color: Hsla) -> Div {
    div()
        .flex_none()
        .size(FIELD)
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL - px(2.0))
        .bg(color.opacity(0.14))
        .child(Icon::new(icon).with_size(px(16.0)).text_color(color))
}

/// The name, and what is known of the size beside it.
pub(super) fn heading(name: SharedString, beside: Option<SharedString>, cx: &App) -> Div {
    let muted = cx.strata().palette().muted.hsla();
    div()
        .flex()
        .items_baseline()
        .gap(space::SMALL)
        .child(div().flex_1().min_w_0().truncate().child(name))
        .children(beside.map(|beside| {
            let beside = div().flex_none().text_size(text::SMALL).child(beside);
            // Makes room for the button of a drive that can go.
            beside
                .text_color(muted)
                .group_hover(CAN_GO, Styled::invisible)
        }))
}

/// The button that takes the drive away, there while the pointer is on the line.
fn eject(volume: &Volume, cx: &Context<PlacesView>) -> Option<Div> {
    let tip = match &volume.release {
        Release::Never => return None,
        Release::Unmount(_) => "Unmount",
        Release::Eject(_) => "Eject",
    };
    let unwanted = volume.clone();
    let button = icon_button("eject", IconName::Eject, Room::Row)
        .tooltip(tip)
        .on_click(cx.listener(move |view, _, _, cx| {
            // Not a click on the place.
            cx.stop_propagation();
            view.release(&unwanted, cx);
        }));
    let button = div()
        .absolute()
        .top(px(2.0))
        .right(space::TIGHT)
        .invisible()
        .group_hover(CAN_GO, Styled::visible)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(button);
    Some(button)
}

/// Where it is, and how full.
fn about(volume: &Volume) -> String {
    let folder = volume.folder.as_path().display();
    volume.capacity.map_or_else(
        || folder.to_string(),
        |capacity| {
            let (used, total) = (capacity.used(), capacity.total());
            format!(
                "{folder}: {used} of {total} used ({}%)",
                capacity.used_percent()
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use onyx_core::{AbsPath, ByteSize, Capacity, Release};

    use super::*;

    #[test]
    fn the_tooltip_tells_the_rest() {
        let folder = AbsPath::parse(std::env::temp_dir()).unwrap();
        let shown = folder.as_path().display().to_string();
        let gigabytes = |count: u64| ByteSize::new(count * 1_000_000_000);
        let mut volume = Volume {
            name: "Backup".into(),
            folder,
            kind: VolumeKind::Internal,
            capacity: Capacity::parse(gigabytes(400), gigabytes(100)).ok(),
            release: Release::Never,
        };
        let words = format!("{shown}: 300.0 GB of 400.0 GB used (75%)");
        assert_eq!(about(&volume), words);
        volume.capacity = None;
        assert_eq!(about(&volume), shown);
    }
}
