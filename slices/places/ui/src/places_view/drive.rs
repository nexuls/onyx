//! What the line of a drive shows: its icon in its colour, and how much room is left.
//!
//! The free space is what people look for, so it stands beside the name. The rest is
//! in the tooltip.

use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, Pixels, SharedString, Stateful, div, px};
use onyx_core::{Volume, VolumeKind};
use onyx_ui::components::CapacityBar;
use onyx_ui::tokens::{Vein, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

/// The colours of drives. Coral is left out, because it looks like the warning of a
/// drive that is nearly full. Amber comes last, since it looks a little like that.
const VEINS: [Vein; 4] = [Vein::Jade, Vein::Azure, Vein::Orchid, Vein::Amber];

/// The side of the field around the icon, which is as high as both lines beside it.
const FIELD: Pixels = px(28.0);

/// `position` counts the drives. Each keeps its colour as long as the order holds.
pub(super) fn fill_with_drive(
    line: Stateful<Div>,
    volume: &Volume,
    icon: IconName,
    position: usize,
    cx: &App,
) -> Stateful<Div> {
    let palette = cx.strata().palette();
    let vein = VEINS[position % VEINS.len()];
    let color = palette.vein(vein).hsla();
    let icon = Icon::new(icon).with_size(px(16.0)).text_color(color);
    let field = div()
        .flex_none()
        .size(FIELD)
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::CONTROL - px(2.0))
        .bg(color.opacity(0.14))
        .child(icon);
    let room = volume.capacity.map(|capacity| {
        let label = format!("Space on {}", volume.name);
        (
            format!("{} free", capacity.free()),
            CapacityBar::new(label, capacity, vein),
        )
    });
    let (free, bar) = room.unzip();
    let first = div()
        .flex()
        .items_baseline()
        .gap(space::SMALL)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(volume.name.clone()),
        )
        .children(free.map(|free| {
            let free = div().flex_none().text_size(text::SMALL).child(free);
            free.text_color(palette.muted.hsla())
        }));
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
    line.py(space::TIGHT + px(1.0))
        .flex()
        .items_center()
        .gap(space::SMALL + px(2.0))
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        .child(field)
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
                .child(first)
                .children(bar)
                .children(without),
        )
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
