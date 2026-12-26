//! The names of branches and tags beside a commit.

use gpui_kit::assets::IconName;
use gpui_kit::{
    App, Bounds, Hsla, Pixels, Point, ShapedLine, SharedString, TextAlign, TransformationMatrix,
    TruncateFrom, Window, fill, point, px, size,
};
use onyx_git::Reference;
use onyx_ui::tokens::{Palette, space, text};
use onyx_ui::{ToHsla, fitted_line};

use super::hues;

const HEIGHT: Pixels = px(18.0);
const PADDING: Pixels = px(6.0);
const ICON: Pixels = px(11.0);
/// Longer names are cut.
const LONGEST: Pixels = px(150.0);
/// How much of its colour is behind a name.
const TINT: f32 = 0.3;

/// Names in a row, ready to be drawn.
pub(super) struct Badges(Vec<Badge>);

struct Badge {
    icon: Option<IconName>,
    line: ShapedLine,
    text: Hsla,
    ground: Hsla,
    edge: Hsla,
}

impl Badges {
    /// Takes as many names as fit. What is left out is counted.
    pub(super) fn new(
        references: &[Reference],
        room: Pixels,
        palette: &Palette,
        window: &Window,
        cx: &App,
    ) -> Self {
        let mut style = window.text_style();
        style.font_size = text::SMALL.into();
        let mut line = |text: String, room: Pixels, color: Hsla| {
            style.color = color;
            fitted_line(
                SharedString::from(text),
                room,
                TruncateFrom::Middle,
                &style,
                window,
                cx,
            )
        };
        let mut badges = Vec::new();
        let mut left = room;
        for (place, reference) in references.iter().enumerate() {
            let (icon, name, colors) = look(reference, palette);
            // The first one is always there, however narrow the list is.
            let longest = if place == 0 {
                left.min(LONGEST)
            } else {
                LONGEST
            };
            let words = longest - PADDING * 2.0 - ICON - space::TIGHT;
            let badge = Badge::new(Some(icon), line(name, words, colors[0]), colors);
            if place > 0 && badge.width() > left {
                let rest = format!("+{}", references.len() - place);
                let colors = [palette.muted, palette.raised, palette.hairline];
                let colors = colors.map(ToHsla::hsla);
                badges.push(Badge::new(None, line(rest, LONGEST, colors[0]), colors));
                break;
            }
            left -= badge.width() + space::TIGHT;
            badges.push(badge);
        }
        Self(badges)
    }

    /// The room that they take, with a gap at the end.
    pub(super) fn width(&self) -> Pixels {
        let widths = self.0.iter().map(|badge| badge.width() + space::TIGHT);
        let all = widths.fold(px(0.0), |all, width| all + width);
        if self.0.is_empty() {
            all
        } else {
            all + space::TIGHT
        }
    }

    /// `start` is in the middle of the height of the row.
    pub(super) fn paint(self, start: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let mut corner = point(start.x, start.y - HEIGHT / 2.0);
        for badge in self.0 {
            let width = badge.width();
            badge.paint(corner, window, cx);
            corner.x += width + space::TIGHT;
        }
    }
}

/// The icon and the name, and the colours of the text, the ground and the edge.
///
/// Each has the colour of its line. What is checked out is filled with it, and the others
/// have as much of it as leaves the name easy to read.
pub(super) fn look(reference: &Reference, palette: &Palette) -> (IconName, String, [Hsla; 3]) {
    let color = hues::name(reference, palette);
    let (icon, name) = match reference {
        Reference::Detached => (IconName::Check, "checked out".into()),
        Reference::Current(name) => (IconName::Check, name.to_string()),
        Reference::Branch(name) => (IconName::GitBranch, name.to_string()),
        Reference::Remote(name) => (IconName::Cloud, name.to_string()),
        Reference::Tag(name) => (IconName::Tag, name.to_string()),
    };
    let (ink, ground) = match reference {
        Reference::Detached | Reference::Current(_) => (palette.base, color),
        Reference::Branch(_) | Reference::Remote(_) | Reference::Tag(_) => {
            (color, palette.raised.mix(color, TINT))
        }
    };
    let ink = palette.readable_on(ink, ground);
    (icon, name, [ink, ground, color].map(ToHsla::hsla))
}

impl Badge {
    const fn new(icon: Option<IconName>, line: ShapedLine, colors: [Hsla; 3]) -> Self {
        let [text, ground, edge] = colors;
        Self {
            icon,
            line,
            text,
            ground,
            edge,
        }
    }

    fn before_words(&self) -> Pixels {
        PADDING + self.icon.map_or(px(0.0), |_| ICON + space::TIGHT)
    }

    fn width(&self) -> Pixels {
        self.before_words() + self.line.width() + PADDING
    }

    fn paint(self, corner: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let ground = Bounds::new(corner, size(self.width(), HEIGHT));
        let ground = fill(ground, self.ground).corner_radii(HEIGHT / 2.0);
        window.paint_quad(ground.border_widths(px(1.0)).border_color(self.edge));
        if let Some(icon) = self.icon {
            let place = corner + point(PADDING, (HEIGHT - ICON) / 2.0);
            let square = Bounds::new(place, size(ICON, ICON));
            let upright = TransformationMatrix::default();
            let painted = window.paint_svg(square, icon.path(), None, upright, self.text, cx);
            if let Err(error) = painted {
                log::debug!("could not draw an icon: {error:#}");
            }
        }
        let words = corner + point(self.before_words(), px(0.0));
        // The colour of the text is part of the line.
        let painted = self
            .line
            .paint(words, HEIGHT, TextAlign::Left, None, window, cx);
        if let Err(error) = painted {
            log::debug!("could not draw a name: {error:#}");
        }
    }
}
