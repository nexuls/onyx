//! The colours of the graph and of the names beside it, so that a name looks like its line.

use onyx_git::{Hue, Owner, Reference};
use onyx_ui::tokens::{Color, Palette, Vein};

/// How much of the text is in the second shade of a colour.
const PALE: f32 = 0.45;

/// The colour of a line.
pub(super) fn line(hue: Hue, palette: &Palette) -> Color {
    let (vein, pale) = match (hue.owner, hue.shade) {
        // These have no name, so two veins with two shades of each are enough.
        (Owner::Nobody, shade) if shade % 2 == 1 => (Vein::Orchid, shade > 1),
        (owner, shade) => (
            vein(owner),
            shade > 1 || (owner != Owner::Nobody && shade > 0),
        ),
    };
    let color = palette.vein(vein);
    // Text can be read on every layer, so what is closer to it can be seen there too.
    if pale {
        color.mix(palette.text, PALE)
    } else {
        color
    }
}

/// The colour of a name: that of its line, or one of its own for a tag.
pub(super) fn name(reference: &Reference, palette: &Palette) -> Color {
    palette.vein(reference.owner().map_or(Vein::Amber, vein))
}

const fn vein(owner: Owner) -> Vein {
    match owner {
        Owner::Current => Vein::Jade,
        Owner::Branch => Vein::Coral,
        Owner::Origin => Vein::Azure,
        Owner::OtherServer => Vein::Orchid,
        Owner::Nobody => Vein::Amber,
    }
}
