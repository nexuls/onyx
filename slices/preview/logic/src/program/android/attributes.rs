//! The attributes that icons are made with. Android goes by the number, and many tools
//! throw the names away. Its own files keep the numbers forever.

/// The name of an attribute, and its number.
#[derive(Clone, Copy)]
pub(super) struct Name(pub(super) &'static str, pub(super) u32);

macro_rules! names {
    ($($constant:ident = $name:literal, $number:literal;)*) => {
        $(pub(super) const $constant: Name = Name($name, $number);)*
    };
}

names! {
    ALPHA = "alpha", 0x0101_031f;
    ANGLE = "angle", 0x0101_01a0;
    CENTER_COLOR = "centerColor", 0x0101_020b;
    CENTER_X = "centerX", 0x0101_01a2;
    CENTER_Y = "centerY", 0x0101_01a3;
    COLOR = "color", 0x0101_01a5;
    DRAWABLE = "drawable", 0x0101_0199;
    END_COLOR = "endColor", 0x0101_019e;
    END_X = "endX", 0x0101_0512;
    END_Y = "endY", 0x0101_0513;
    FILL_ALPHA = "fillAlpha", 0x0101_04cc;
    FILL_COLOR = "fillColor", 0x0101_0404;
    FILL_TYPE = "fillType", 0x0101_051e;
    ICON = "icon", 0x0101_0002;
    INSET = "inset", 0x0101_04b5;
    INSET_BOTTOM = "insetBottom", 0x0101_01ba;
    INSET_LEFT = "insetLeft", 0x0101_01b7;
    INSET_RIGHT = "insetRight", 0x0101_01b8;
    INSET_TOP = "insetTop", 0x0101_01b9;
    OFFSET = "offset", 0x0101_0514;
    PATH_DATA = "pathData", 0x0101_0405;
    PIVOT_X = "pivotX", 0x0101_01b5;
    PIVOT_Y = "pivotY", 0x0101_01b6;
    RADIUS = "gradientRadius", 0x0101_01a4;
    ROTATION = "rotation", 0x0101_0326;
    ROUND_ICON = "roundIcon", 0x0101_052c;
    SCALE_X = "scaleX", 0x0101_0324;
    SCALE_Y = "scaleY", 0x0101_0325;
    SOURCE = "src", 0x0101_0119;
    START_COLOR = "startColor", 0x0101_019d;
    START_X = "startX", 0x0101_0510;
    START_Y = "startY", 0x0101_0511;
    STROKE_ALPHA = "strokeAlpha", 0x0101_04cb;
    STROKE_CAP = "strokeLineCap", 0x0101_040b;
    STROKE_COLOR = "strokeColor", 0x0101_0406;
    STROKE_JOIN = "strokeLineJoin", 0x0101_040c;
    STROKE_WIDTH = "strokeWidth", 0x0101_0407;
    TINT = "tint", 0x0101_0121;
    TRANSLATE_X = "translateX", 0x0101_045a;
    TRANSLATE_Y = "translateY", 0x0101_045b;
    TYPE = "type", 0x0101_01a1;
    VIEWPORT_HEIGHT = "viewportHeight", 0x0101_0403;
    VIEWPORT_WIDTH = "viewportWidth", 0x0101_0402;
}
